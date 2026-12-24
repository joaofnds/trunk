import { untrack } from "svelte";
import type { DiffRequestOptions } from "../command-arguments.js";
import { resolveDiffTarget } from "../diff/diff-in-view.js";
import type { LoadedDiff } from "../diff/loaded-diffs.js";
import {
	RevisionDetails,
	readCommitDetails,
	readCommitFile,
} from "../diff/revision-details.svelte.js";
import { RevisionDiff } from "../diff/revision-diff.svelte.js";
import { reportErrorToast } from "../error-report.js";
import type { FileKey } from "../files/file-status.js";
import { isTrunkError } from "../invoke.js";
import {
	failedForNoConnection,
	machineConnections,
} from "../machines/machine-connections.svelte.js";
import { machineOf } from "../path.js";
import { span } from "../perf.js";
import type { Scheduler } from "../scheduler.js";

/** How long the read of a pressed commit may go on before the details pane
 *  says it is loading that commit. A read that is over sooner shows no sign,
 *  so a repository on this machine does not flash one at every press. */
export const COMMIT_READ_MOMENT_MS = 300;

/** What a press opens once the commit it names is on show. */
export interface CommitOpening {
	readonly open: () => Promise<void>;
	/** Whether what was pressed still wants the commit, asked while it is read. */
	readonly wanted?: () => boolean;
	/** Told of a press dropped because nothing wanted it any more. */
	readonly ondropped?: () => void;
}

interface CommitRead {
	readonly oid: string;
	readonly opening?: CommitOpening;
	readonly landed: Promise<void>;
}

interface CommitSelectionView<DetailPanel> {
	readonly scheduler: Scheduler;
	/** The repository on show, or null once its view is gone. */
	readonly repository: () => string | null;
	readonly options: () => DiffRequestOptions;
	readonly treeView: () => boolean;
	readonly loadDetailPanel: () => Promise<{ default: DetailPanel }>;
	/** Told that a newly read commit is about to replace what is on show. */
	readonly onland: () => void;
	/** Told that `path` of the commit is about to open. */
	readonly onopenfile: (path: FileKey) => void;
}

/**
 * The commit chosen in the graph, with its details and the diff of one of its
 * files. A press names the commit at once, and what is on show stays until the
 * pressed commit is read whole, so the panes never mix two commits.
 *
 * Construct during component initialisation: it reads the machine connections
 * from context.
 */
export class CommitSelection<DetailPanel> {
	readonly details = new RevisionDetails();
	readonly diff: RevisionDiff<string>;
	/** How far down the details of each commit were left. */
	readonly scrollTops = new Map<string, number>();
	#oid = $state<string | null>(null);
	#requestedOid = $state<string | null>(null);
	// What draws the details. A press reads it along with them, so the pane has
	// one thing to wait for and one sign to wait behind.
	#DetailPanel = $state.raw<DetailPanel | null>(null);
	#fileInView = $state<FileKey | null>(null);
	#empty = $state(false);
	// Presses on the same commit share its read. The last press chooses what to
	// open, including when the read resumes after a disconnect.
	#read = $state.raw<CommitRead | null>(null);
	#generation = 0;
	#awaitedMachine = $state<string | null>(null);
	// A press whose read lost its connection is read once more, at once while the
	// machine is still connected. A server that ends on that read would otherwise
	// be connected to and asked again without end, so a second end is reported.
	#endedOnce = false;
	#overdue = $state(false);
	readonly #pending = $derived(this.#requestedOid !== this.#oid);

	constructor(private readonly view: CommitSelectionView<DetailPanel>) {
		this.diff = new RevisionDiff({
			repository: view.repository,
			source: () => this.#oid,
			files: () => this.details.files,
			read: readCommitFile,
		});
		const connections = machineConnections();

		$effect(() => this.#watchPendingRead());
		$effect(() => this.#dropUnwantedRead());
		$effect(() => {
			const machine = this.#awaitedMachine;
			if (machine === null || connections?.notConnected(machine) !== null)
				return;

			untrack(() => this.#readAgain());
		});
	}

	/** The commit on show. */
	get oid() {
		return this.#oid;
	}

	/** The commit pressed last, which is on show once it is read. */
	get requestedOid() {
		return this.#requestedOid;
	}

	/** The pressed commit, once its read has gone on for long enough to say so. */
	get loadingOid() {
		const says = this.#overdue || this.#awaitedMachine !== null;

		return this.#pending && says ? this.#requestedOid : null;
	}

	/** The machine the pressed commit's read waits for, once that read failed
	 *  because the machine could not be reached or its connection ended first.
	 *  The press stands, and is read again as soon as the machine is connected. */
	get awaitedMachine() {
		return this.#awaitedMachine;
	}

	get DetailPanel() {
		return this.#DetailPanel;
	}

	/** The file opened last, which the next commit opens too when it has it.
	 *  Null once the user closed the diff. */
	get fileInView() {
		return this.#fileInView;
	}

	/** Whether the commit on show has no file to keep the diff open on. It stays
	 *  false while a commit is being read, whose files are not known yet. */
	get empty() {
		return this.#empty;
	}

	async press(oid: string, opening?: CommitOpening) {
		if (this.#oid === oid && this.details.detail?.oid === oid) {
			this.cancel();
			await opening?.open();
			return;
		}

		if (this.#read?.oid === oid) {
			this.#read = { ...this.#read, opening };
			await this.#read.landed;
			return;
		}

		this.#requestedOid = oid;
		this.#endedOnce = false;
		await this.#start(oid, opening);
	}

	/** Names `oid` as pressed before its read starts, so nothing shows another
	 *  commit as the current one meanwhile. */
	expect(oid: string) {
		this.#requestedOid = oid;
	}

	/** Drops the press being read, and leaves the commit on show. */
	cancel() {
		this.#generation += 1;
		this.#read = null;
		this.#awaitedMachine = null;
		this.#requestedOid = this.#oid;
	}

	clear() {
		this.cancel();
		this.closeFile();
		this.#requestedOid = null;
		this.#oid = null;
		this.details.show(null);
		this.diff.reset();
	}

	async openFile(path: FileKey) {
		this.view.onopenfile(path);
		this.#empty = false;
		this.#fileInView = path;
		if (this.diff.path === path) return;

		const options = this.view.options();
		if (!this.diff.reuse(path, options)) await this.#readFile(path, options);
	}

	closeFile() {
		this.diff.close();
		this.#fileInView = null;
		this.#empty = false;
	}

	async #readFile(path: FileKey, options: DiffRequestOptions) {
		await span("diff.openCommitFile", async (observation) => {
			observation.attr("path", path);
			const loaded = await this.diff.reload(path, options);
			if (!loaded) return;

			let lines = 0;
			for (const hunk of loaded.diff?.hunks ?? []) lines += hunk.lines.length;

			observation.attr("lines", lines);
			observation.attr("fullFile", String(options.showFullFile));
		});
	}

	#start(oid: string, opening?: CommitOpening): Promise<void> {
		const repository = this.view.repository();
		if (repository === null) return Promise.resolve();

		const generation = ++this.#generation;
		const isCurrent = () =>
			generation === this.#generation &&
			repository === this.view.repository() &&
			(this.#read?.opening?.wanted?.() ?? true);
		this.#awaitedMachine = null;
		const landed = this.#readCommit(repository, oid, isCurrent);
		this.#read = { oid, opening, landed };

		return landed;
	}

	async #readCommit(
		repository: string,
		oid: string,
		isCurrent: () => boolean,
	): Promise<void> {
		try {
			const [commit, panel] = await Promise.all([
				readCommitDetails({ path: repository, oid }),
				// Why the browser could not read the code is nothing a user can act
				// on, so the read fails with no reason of its own.
				this.view.loadDetailPanel().catch(() => Promise.reject()),
			]);
			if (!isCurrent()) return;

			const kept = this.#keptFile(commit.files);
			const keptDiff =
				kept?.kind === "file"
					? await this.#readAhead(repository, oid, kept.path)
					: null;
			if (!isCurrent()) return;

			this.view.onland();
			this.diff.close();
			this.#empty = false;
			this.#oid = oid;
			this.details.show(commit);
			this.#DetailPanel = panel.default;
			if (kept?.kind === "file" && keptDiff)
				this.diff.remember({ source: oid, path: kept.path }, keptDiff);

			await this.#openAfterRead(kept);
		} catch (error) {
			if (isCurrent()) this.#fail(error, repository);
		}
	}

	/** What of this commit keeps the open diff open, when no press chose. */
	#keptFile(files: Parameters<typeof resolveDiffTarget>[1]) {
		if (this.#read?.opening !== undefined || this.#fileInView === null)
			return null;

		return resolveDiffTarget(this.#fileInView, files, this.view.treeView());
	}

	async #openAfterRead(kept: ReturnType<typeof resolveDiffTarget> | null) {
		const opening = this.#read?.opening;
		this.#read = null;
		if (opening) await opening.open();
		else if (kept === null || this.#fileInView === null) return;
		else if (kept.kind === "file") await this.openFile(kept.path);
		else this.#empty = true;
	}

	#fail(error: unknown, repository: string) {
		const ended = isTrunkError(error) && error.code === "connection_ended";
		if (failedForNoConnection(error) && !(ended && this.#endedOnce)) {
			this.#endedOnce ||= ended;
			this.#awaitedMachine = machineOf(repository);
			return;
		}

		reportErrorToast(error, "Could not load commit details");
		this.cancel();
	}

	/** Reads the diff the pressed commit will open before that commit is on show,
	 *  so the pane goes from one commit's diff to the next and never shows a
	 *  loading pane between them. A failed read yields null: the open that follows
	 *  reads the file again and reports that failure. */
	async #readAhead(
		repository: string,
		source: string,
		path: FileKey,
	): Promise<LoadedDiff | null> {
		const options = this.view.options();
		try {
			const [diff] = await readCommitFile({
				repository,
				source,
				path,
				options,
			});

			return { diff, options };
		} catch {
			return null;
		}
	}

	#readAgain() {
		this.#awaitedMachine = null;
		if (this.#read) void this.#start(this.#read.oid, this.#read.opening);
	}

	#watchPendingRead() {
		if (!this.#pending) return;

		const { scheduler } = this.view;
		const moment = scheduler.setTimeout(() => {
			this.#overdue = true;
		}, COMMIT_READ_MOMENT_MS);
		return () => {
			scheduler.clearTimeout(moment);
			this.#overdue = false;
		};
	}

	#dropUnwantedRead() {
		const opening = this.#read?.opening;
		if (opening === undefined || (opening.wanted?.() ?? true)) return;

		untrack(() => this.cancel());
		opening.ondropped?.();
	}
}
