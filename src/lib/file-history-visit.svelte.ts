import type { DiffHunk, FileDiff, OriginRefusal } from "./command-replies.js";
import { CommitFiles, type FilesRead } from "./commit-files.svelte.js";
import { errorMessage, reportErrorToast } from "./error-report.js";
import type {
	FileChange,
	FileHistories,
	FileHistoryPage,
	FileStart,
	HistoryScope,
	LineSpan,
	PressStart,
	PressStep,
} from "./file-history.js";
import { fileKey } from "./file-status.js";
import type { LineAuthor } from "./line-author.js";
import { lineBeforeChange } from "./line-before-change.js";
import type { ShownFile, ShownLines } from "./shown-file.js";

/** Where the read of the listed history stands. */
export type HistoryStatus =
	| { readonly status: "loading" }
	| { readonly status: "ready" }
	| { readonly status: "failed"; readonly message: string };

/** A version of a file the reader reads: the file as one commit holds it, with
 *  that commit's change to it, at a line or from its top. */
export interface FileVersion {
	readonly commit: string;
	/** The file's path key in that commit. */
	readonly path: string;
	readonly line: number | null;
}

/** What a reader pressed for history on: lines of the file one side of a view
 *  shows, or that side's whole file. */
export type PressTarget =
	| { readonly kind: "lines"; readonly shown: ShownLines }
	| { readonly kind: "file"; readonly shown: ShownFile };

/** Where a press stands: under way, failed, refused for the file, or pressed,
 *  with the uncommitted changes it passed and the histories it lists: each
 *  commit's it reached below them, none where no commit holds the lines
 *  pressed. */
export type PressState =
	| { readonly status: "pressing" }
	| { readonly status: "failed"; readonly message: string }
	| { readonly status: "refused"; readonly reason: OriginRefusal }
	| {
			readonly status: "pressed";
			readonly steps: readonly PressStep[];
			readonly starts: readonly HistoryScope[];
	  };

/** A press and where it stands, with how many times the working tree, the
 *  index or HEAD had changed when it was made. */
export interface Press {
	readonly target: PressTarget;
	readonly state: PressState;
	readonly localWorkChanges: number;
}

const PRESSING: PressState = { status: "pressing" };

const PRESS_FAILURES: Record<PressTarget["kind"], string> = {
	lines: "Could not follow these lines",
	file: "Could not read where the file's history starts",
};

/** A history listed, with the press that reached it, where one did, and what
 *  the diff it was pressed from shows. */
interface Listed {
	readonly file: HistoryScope;
	readonly pressed: Press | null;
	readonly diff: PressedDiff | null;
}

/** The diff a history was pressed from, named as `diff` names the one on show,
 *  and the listed change it shows, or null where it shows no commit's. */
interface PressedDiff {
	readonly name: string;
	readonly change: string | null;
}

/** What the history showed when the reader left it to look at a commit
 *  elsewhere, for the reader to come back to as they left it. */
interface LeftHistory {
	/** The history listed, or null where the press listed none. */
	readonly file: HistoryScope | null;
	readonly changes: readonly FileChange[];
	readonly more: boolean;
	readonly read: boolean;
	readonly version: FileVersion | null;
	readonly listedBefore: Listed | null;
	readonly pressed: Press | null;
	readonly diff: PressedDiff | null;
	readonly reopen: () => Promise<void>;
}

/** How many pages past the first the history reads to reach the change it was
 *  opened for. The backend lists a commit's file from HEAD only within them. */
const PAGES_TO_REACH = 10;

/**
 * A reader's visit to a file's history: the changes listed for one file, or for
 * a run of its lines, the version of the file they are reading, and the
 * history listed when they left the diff.
 */
export class FileHistoryVisit {
	readonly #histories: FileHistories;
	#file = $state.raw<HistoryScope | null>(null);
	#changes = $state.raw<readonly FileChange[]>([]);
	#more = $state(false);
	#status = $state.raw<HistoryStatus>({ status: "loading" });
	/** Counts the histories opened, so a page read for one the reader has left is dropped. */
	#listing = 0;
	#readingOlder: {
		readonly listing: number;
		readonly read: Promise<void>;
	} | null = null;
	#version = $state.raw<FileVersion | null>(null);
	readonly #diffOnShow: () => string | null;
	#diff = $state.raw<PressedDiff | null>(null);
	#left = $state.raw<LeftHistory | null>(null);
	/** The history listed when the reader left the diff, which Back to diff lists again. */
	#listedBefore: Listed | null = null;
	/** Counts the asks for the version before a change, so the answer to one
	 *  the reader asked again over is dropped. */
	#askedBefore = 0;
	readonly #changedFiles: CommitFiles<FileDiff>;
	#pressed = $state.raw<Press | null>(null);
	/** Counts the presses, so the answer to one the reader moved on from is dropped. */
	#pressing = 0;
	/** Counts the changes to the working tree, the index and HEAD, so a press
	 *  on one of them is current only until the next. */
	#localWorkChanges = $state(0);

	constructor(props: {
		histories: FileHistories;
		/** Names the diff on show, or null while there is none, so the history
		 *  marks the change it shows only while it is the one pressed from. */
		diff: () => string | null;
	}) {
		this.#histories = props.histories;
		this.#diffOnShow = props.diff;
		this.#changedFiles = new CommitFiles({
			read: (commit) => props.histories.filesOf(commit),
			failure: "Could not list the commit's files",
		});
	}

	/** The file whose history is listed, with the lines it follows where it
	 *  follows a run of them, or null while no history is open. */
	get file(): HistoryScope | null {
		return this.#file;
	}

	/** Whether the listed history is the one `scope` names. */
	lists(scope: HistoryScope): boolean {
		return sameFile(scope, this.#file);
	}

	/** Whether the history is open: a file's history listed, or a press shown. */
	get shown(): boolean {
		return this.#pressed !== null || this.#file !== null;
	}

	/** The press the history shows, or null where none was made. */
	get pressed(): Press | null {
		return this.#pressed;
	}

	/** Whether the press the history shows is the one `target` names, made
	 *  since the side it was made on last changed. */
	presses(target: PressTarget): boolean {
		const pressed = this.#pressed;
		if (pressed === null || !sameTarget(pressed.target, target)) return false;

		return (
			pressed.target.shown.side.type === "commit" ||
			pressed.localWorkChanges === this.#localWorkChanges
		);
	}

	/** Records that the working tree, the index or HEAD changed, so a press
	 *  made on one of them before is no longer the one pressing again makes. */
	localWorkChanged(): void {
		this.#localWorkChanges++;
	}

	/** The history the press reached that the history lists, or undefined
	 *  where it lists none the press reached. */
	get reached(): HistoryScope | undefined {
		const state = this.#pressed?.state;
		if (state?.status !== "pressed") return undefined;

		return state.starts.find((start) => sameFile(start, this.#file));
	}

	/** The uncommitted changes the press passed, newest first, while the history
	 *  listed is one it reached, or where it reached none. */
	get steps(): readonly PressStep[] {
		const state = this.#pressed?.state;
		if (state?.status !== "pressed") return [];
		if (state.starts.length > 0 && this.reached === undefined) return [];

		return state.steps;
	}

	/** Follows `target` through the uncommitted changes to the commits below
	 *  them, and lists the history of the commit it reaches, where it reaches
	 *  one. Lines a merge brought from several commits list none, since no one
	 *  history holds them. */
	press(target: PressTarget): Promise<void> {
		const name = this.#version === null ? this.#diffOnShow() : null;
		return this.#press(target, { diff: name, change: null });
	}

	/** Presses `target`, then lists the history it reaches where it reaches one,
	 *  down to `change`, or to the change the side pressed on shows. `diff` names
	 *  the diff pressed from, where the reader pressed from one. */
	async #press(
		target: PressTarget,
		{ diff, change }: { diff: string | null; change: string | null },
	) {
		const pressing = this.#begin(target);
		const localWorkChanges = this.#localWorkChanges;

		let reached: Reached;
		try {
			reached = await this.#reach(target);
		} catch (e) {
			if (pressing !== this.#pressing) return;

			const message = errorMessage(e, PRESS_FAILURES[target.kind]);
			const state: PressState = { status: "failed", message };
			this.#pressed = { target, state, localWorkChanges };
			return;
		}
		if (pressing !== this.#pressing) return;

		const { state, shown } = reached;
		this.#pressed = { target, state, localWorkChanges };
		if (diff !== null) this.#diff = { name: diff, change: shown };
		const starts = state.status === "pressed" ? state.starts : [];
		const [only] = starts;
		if (starts.length !== 1 || only === undefined) return;

		// A line history may never list the commit it was pressed on, so it is
		// read no further than its first page to find it.
		const sought = change ?? (target.kind === "file" ? shown : null);
		await this.#listDownTo(only, sought);
	}

	/** Shows `target` pressed in place of any history listed, and returns the
	 *  press's turn, which a later press takes. */
	#begin(target: PressTarget): number {
		const pressing = ++this.#pressing;
		this.#pressed = {
			target,
			state: PRESSING,
			localWorkChanges: this.#localWorkChanges,
		};
		this.#listing++;
		this.#left = null;
		this.#diff = null;
		this.#file = null;
		this.#changes = [];
		this.#more = false;
		return pressing;
	}

	/** Forgets the press shown, and drops the answer to one under way, for a
	 *  history no press reached. */
	#dropPress(): void {
		this.#pressing++;
		this.#pressed = null;
	}

	async #reach(target: PressTarget): Promise<Reached> {
		if (target.kind === "file") {
			const starts = await this.#histories.fileStarts(target.shown);
			return {
				state: {
					status: "pressed",
					steps: [],
					starts: starts.map(({ commit, path }) => ({ commit, path })),
				},
				shown: changeShown(starts),
			};
		}

		const { side } = target.shown;
		const shown = side.type === "commit" ? side.oid : null;
		const pressed = await this.#histories.press(target.shown);
		if (pressed.status === "refused") return { state: pressed, shown };

		return {
			state: {
				status: "pressed",
				steps: pressed.steps,
				starts: pressed.starts.map(startScope),
			},
			shown,
		};
	}

	get changes(): readonly FileChange[] {
		return this.#changes;
	}

	/** Whether changes older than the listed ones follow them. */
	get more(): boolean {
		return this.#more;
	}

	get status(): HistoryStatus {
		return this.#status;
	}

	/** The version the reader reads, or null while they read the diff they came from. */
	get version(): FileVersion | null {
		return this.#version;
	}

	/** Where the version read, or the diff the history was pressed from while the
	 *  reader reads it, stands among the listed changes, or -1 where it is not
	 *  one of them. */
	get chosen(): number {
		const commit =
			this.#version === null ? this.#pressedDiff?.change : this.#version.commit;
		if (commit == null) return -1;

		return this.#changes.findIndex((change) => change.commit === commit);
	}

	/** Whether the reader reads the diff the history was pressed from, and that
	 *  diff shows work no commit holds. */
	get onUncommitted(): boolean {
		return this.#version === null && this.#pressedDiff?.change === null;
	}

	/** Whether the history was pressed from a diff of work no commit holds,
	 *  which `showUncommitted` returns to. */
	get fromUncommitted(): boolean {
		return this.#pressedDiff?.change === null;
	}

	/** The diff the history was pressed from, while it is still the one the
	 *  versions lie over. */
	get #pressedDiff(): PressedDiff | null {
		const diff = this.#diff;
		return diff !== null && diff.name === this.#diffOnShow() ? diff : null;
	}

	/** The files the commit of the version read changed, or null while the
	 *  reader reads the diff they came from. */
	get changedFiles(): FilesRead<FileDiff> | null {
		return this.#changedFiles.state;
	}

	/** Whether the version read is of the file the history lists, or of the
	 *  file it starts from while that history is read. */
	get showsListedFile(): boolean {
		const version = this.#version;
		const file = this.#file;
		if (version === null) return false;
		if (file === null) return this.#pressingFor(version);
		if (file.commit === version.commit && file.path === version.path)
			return true;

		return this.#changes[this.chosen]?.path === version.path;
	}

	#pressingFor(version: FileVersion): boolean {
		const pressed = this.#pressed;
		if (pressed?.state.status !== "pressing") return false;

		const { side, path } = pressed.target.shown;
		return (
			side.type === "commit" &&
			side.oid === version.commit &&
			path === version.path
		);
	}

	/** Lists the changes `file` names from its commit back. */
	open(file: HistoryScope): Promise<void> {
		this.#dropPress();
		this.#diff = null;
		return this.#list(file);
	}

	/** Lists `file`'s history from pages already read. */
	#listRead(file: HistoryScope, page: FileHistoryPage): void {
		this.#listing++;
		this.#file = file;
		this.#changes = page.changes;
		this.#more = page.more;
		this.#status = { status: "ready" };
	}

	/** Lists `file`'s history, reading older pages until it lists `change`. */
	async #listDownTo(file: HistoryScope, change: string | null): Promise<void> {
		const read = this.#list(file);
		const listing = this.#listing;
		await read;

		for (let page = 0; page < PAGES_TO_REACH && change !== null; page++) {
			if (listing !== this.#listing || !this.#more) return;
			if (this.#status.status !== "ready" || this.#listed(change)) return;

			await this.loadOlder();
		}
	}

	#listed(commit: string): boolean {
		return this.#changes.some((change) => change.commit === commit);
	}

	#list(file: HistoryScope): Promise<void> {
		this.#left = null;
		this.#file = file;
		this.#changes = [];
		this.#more = false;

		return this.#readPage(file, 0);
	}

	/** Reads the listed file's history again, as after a read that failed, or
	 *  presses again where the press failed. */
	retry(): Promise<void> {
		const file = this.#file;
		if (file !== null) return this.#list(file);

		const pressed = this.#pressed;
		if (pressed?.state.status !== "failed") return Promise.resolve();

		return this.press(pressed.target);
	}

	/** Lists the changes older than the listed ones. */
	loadOlder(): Promise<void> {
		const file = this.#file;
		if (file === null || !this.#more) return Promise.resolve();

		const reading = this.#readingOlder;
		if (reading?.listing === this.#listing) return reading.read;

		const read = this.#readPage(file, this.#changes.length).finally(() => {
			if (this.#readingOlder?.read === read) this.#readingOlder = null;
		});
		this.#readingOlder = { listing: this.#listing, read };
		return read;
	}

	async #readPage(file: HistoryScope, skip: number): Promise<void> {
		const listing = skip === 0 ? ++this.#listing : this.#listing;
		this.#status = { status: "loading" };

		try {
			const page = await this.#histories.pageOf(file, skip);
			if (listing !== this.#listing) return;

			this.#changes = [...this.#changes, ...page.changes];
			this.#more = page.more;
			this.#status = { status: "ready" };
		} catch (e) {
			if (listing !== this.#listing) return;

			const message = errorMessage(e, "Could not read the file's history");
			this.#status = { status: "failed", message };
		}
	}

	/** Shows the file as `change` left it, from its top, or at the lines the
	 *  history follows: the first it wrote, else the first of them. */
	show(change: FileChange): Promise<void> {
		const lines = change.lines ?? [];
		const opening = lines.find((line) => line.written) ?? lines[0];

		return this.#visit({
			commit: change.commit,
			path: change.path,
			line: opening?.number ?? null,
		});
	}

	/** Shows the change listed before the chosen one, reading older changes to
	 *  reach it, or the newest one where the reader reads none of them. */
	async older(): Promise<void> {
		const chosen = this.chosen;
		if (chosen < 0 && this.#version !== null) return;

		if (chosen === this.#changes.length - 1) await this.loadOlder();
		const next = this.#changes[chosen + 1];
		if (next !== undefined) await this.show(next);
	}

	/** Shows the change listed after the chosen one, or the uncommitted work the
	 *  history was pressed from after the newest. */
	newer(): Promise<void> {
		if (this.chosen === 0 && this.fromUncommitted) this.showUncommitted();
		const next = this.#changes[this.chosen - 1];
		if (this.chosen > 0 && next !== undefined) return this.show(next);
		return Promise.resolve();
	}

	/** Shows the diff of uncommitted work the history was pressed from again,
	 *  with the history still listed. */
	showUncommitted(): void {
		if (this.fromUncommitted) this.#endVisit();
	}

	/** Shows the file at `path` as the commit of the version read left it, from
	 *  its top, with the history still listing the file it lists. */
	showFile(path: string): Promise<void> {
		const version = this.#version;
		if (version === null) return Promise.resolve();

		return this.#visit({ commit: version.commit, path, line: null });
	}

	/** Shows the file the commit changed that is listed after the one shown. */
	nextFile(): Promise<void> {
		const files = this.#listedFiles();
		return this.#showListed(files[this.#shownFile(files) + 1]);
	}

	/** Shows the file the commit changed that is listed before the one shown. */
	previousFile(): Promise<void> {
		const files = this.#listedFiles();
		const shown = this.#shownFile(files);
		return this.#showListed(shown > 0 ? files[shown - 1] : undefined);
	}

	/** Reads again the files the commit of the version read changed, as after a
	 *  read that failed. */
	retryChangedFiles(): Promise<void> {
		const version = this.#version;
		if (version === null) return Promise.resolve();

		return this.#changedFiles.retry(version.commit);
	}

	/** Lists the history of the file shown, with the version kept in place, where
	 *  that file is not the one the history lists. */
	follow(): Promise<void> {
		const version = this.#version;
		if (version === null || this.#file === null || this.showsListedFile)
			return Promise.resolve();

		const { commit, path } = version;
		const shown: ShownFile = { side: { type: "commit", oid: commit }, path };
		return this.#press({ kind: "file", shown }, { diff: null, change: commit });
	}

	/** Shows the file at `path` as the commit of the version read left it, and
	 *  lists its history from that commit, as `follow` does. */
	async followFile(path: string): Promise<void> {
		const shown = this.showFile(path);
		await Promise.all([shown, this.follow()]);
	}

	/** Shows the commit that last changed the credited line of `shown`, at that
	 *  line, in the history of that file. */
	showLastChange(author: LineAuthor, shown: ShownFile): Promise<void> {
		return this.#showIn(shown, {
			commit: author.commit,
			path: author.sourcePath,
			line: author.sourceLine,
		});
	}

	/** Shows the version of the file before the commit that last changed the
	 *  credited line of `shown`, at the line that stood there in its place, in the
	 *  history of that file. Stays where it is for a commit with no version before
	 *  it, and where the reader moved on before the answer came. */
	async showBeforeChange(author: LineAuthor, shown: ShownFile): Promise<void> {
		const before = author.before;
		if (before === null) return;

		const asked = ++this.#askedBefore;
		const version = this.#version;
		const file = this.#file;
		const movedOn = () =>
			asked !== this.#askedBefore ||
			version !== this.#version ||
			file !== this.#file;

		let page: FileHistoryPage;
		let hunks: readonly DiffHunk[];
		try {
			[page, hunks] = await Promise.all([
				this.#histories.pageOf(before, 0),
				this.#histories.hunksBetween(before.commit, {
					commit: author.commit,
					path: author.sourcePath,
				}),
			]);
		} catch (e) {
			if (!movedOn())
				reportErrorToast(e, "Could not read the file before this change");
			return;
		}

		const newest = page.changes[0];
		if (movedOn() || newest === undefined) return;

		await this.#showIn(shown, {
			commit: newest.commit,
			path: newest.path,
			line: lineBeforeChange(hunks, author.sourceLine),
		});
	}

	/** Shows `version` in the history of `shown`, the file it was reached from,
	 *  unless the listed history holds it. A line copied from another file came
	 *  from a commit that history does not hold, and lists that file's instead. */
	async #showIn(shown: ShownFile, version: FileVersion): Promise<void> {
		const diff = this.#version === null ? this.#diffOnShow() : null;
		const visited = this.#visit(version);
		if (this.#file !== null && this.chosen >= 0) return visited;

		const pressed = this.#press(
			{ kind: "file", shown },
			{ diff, change: version.commit },
		);
		const pressing = this.#pressing;
		await Promise.all([visited, pressed]);
		const shows = this.#version;
		if (pressing !== this.#pressing || shows === null) return;
		if (!sameVersion(shows, version) || this.chosen >= 0) return;

		this.#dropPress();
		await this.#list({ commit: version.commit, path: version.path });
	}

	#showListed(file: FileDiff | undefined): Promise<void> {
		if (file === undefined) return Promise.resolve();
		return this.showFile(fileKey(file));
	}

	#listedFiles(): readonly FileDiff[] {
		const listed = this.#changedFiles.state;
		return listed?.status === "ready" ? listed.files : [];
	}

	/** Where the file shown stands among `files`, or -1 where it is not one of them. */
	#shownFile(files: readonly FileDiff[]): number {
		const version = this.#version;
		if (version === null) return -1;

		return files.findIndex((file) => fileKey(file) === version.path);
	}

	/** Ends the visit on the diff the reader came from, with the history they had listed then. */
	backToDiff(): Promise<void> {
		const listed = this.#listedBefore;
		this.#endVisit();
		if (listed === null) {
			this.close();
			return Promise.resolve();
		}

		this.#dropPress();
		this.#pressed = listed.pressed;
		this.#diff = listed.diff;
		if (sameFile(listed.file, this.#file)) return Promise.resolve();

		return this.#listDownTo(listed.file, listed.diff?.change ?? null);
	}

	/** Closes the history, and ends the visit on the diff the reader came from. */
	close(): void {
		this.#endVisit();
		this.#dropPress();
		this.#listing++;
		this.#diff = null;
		this.#file = null;
		this.#changes = [];
		this.#more = false;
	}

	/** Closes the history and keeps what it showed, for `returnToHistory` to
	 *  bring back over what `reopen` opens again: the diff it lay over, which the
	 *  reader closes on the way out. */
	leave(reopen: () => Promise<void>): void {
		const file = this.#file;
		if (file === null && this.#pressed === null) return;

		const left: LeftHistory = {
			file,
			changes: this.#changes,
			more: this.#more,
			read: this.#status.status === "ready",
			version: this.#version,
			listedBefore: this.#listedBefore,
			pressed: this.#pressed,
			diff: this.#diff,
			reopen,
		};
		this.close();
		this.#left = left;
	}

	/** Whether the reader left a history that `returnToHistory` shows again. */
	get canReturn(): boolean {
		return this.#left !== null;
	}

	/** Opens again what the history lay over, then shows what the history
	 *  showed when the reader left it, with the pages they had read, reading the
	 *  history again only where it had not been read, and pressing again where
	 *  the reader left a press under way. */
	async returnToHistory(): Promise<void> {
		const left = this.#left;
		if (left === null) return;

		this.#left = null;
		await left.reopen();

		const files = this.#setVersion(left.version);
		this.#listedBefore = left.listedBefore;
		const { file, pressed } = left;
		if (pressed?.state.status === "pressing") {
			await this.press(pressed.target);
			return;
		}

		this.#pressed = pressed;
		this.#diff = left.diff;
		if (file === null) return;

		if (left.read) this.#listRead(file, left);
		else await this.#list(file);
		await files;
	}

	#visit(version: FileVersion): Promise<void> {
		const current = this.#version;
		if (
			current !== null &&
			this.#file !== null &&
			sameVersion(current, version)
		)
			return this.#changedFiles.list(version.commit);

		if (current === null && this.#file !== null)
			this.#listedBefore = {
				file: this.#file,
				pressed: this.#pressed,
				diff: this.#diff,
			};
		return this.#setVersion(version);
	}

	/** Shows `version`, and lists the files its commit changed where they are
	 *  not listed already. */
	#setVersion(version: FileVersion | null): Promise<void> {
		this.#version = version;
		if (version !== null) return this.#changedFiles.list(version.commit);

		this.#changedFiles.clear();
		return Promise.resolve();
	}

	#endVisit(): void {
		void this.#setVersion(null);
		this.#listedBefore = null;
	}
}

/** What a press reached: its state, and the change the side pressed on shows, or
 *  null where that side shows no commit's. */
interface Reached {
	readonly state: PressState;
	readonly shown: string | null;
}

function changeShown(starts: readonly FileStart[]): string | null {
	return starts.length === 1 ? starts[0].change : null;
}

function sameFile(a: HistoryScope, b: HistoryScope | null): boolean {
	if (b === null || a.path !== b.path) return false;

	return a.commit === b.commit && sameSpans(a.lines, b.lines);
}

/** The history a press lists from `start`: the block of lines the start holds,
 *  or the whole file there. */
function startScope(start: PressStart): HistoryScope {
	const file = { commit: start.commit, path: start.path };
	if (start.lines === null) return file;

	return { ...file, lines: start.lines };
}

function sameTarget(a: PressTarget, b: PressTarget): boolean {
	if (!sameShownFile(a.shown, b.shown)) return false;
	if (a.kind === "file" || b.kind === "file") return a.kind === b.kind;

	return (
		a.shown.lines.first === b.shown.lines.first &&
		a.shown.lines.last === b.shown.lines.last &&
		a.shown.shownId === b.shown.shownId &&
		a.shown.ignoreWhitespace === b.shown.ignoreWhitespace
	);
}

function sameShownFile(a: ShownFile, b: ShownFile): boolean {
	const aOid = a.side.type === "commit" ? a.side.oid : null;
	const bOid = b.side.type === "commit" ? b.side.oid : null;

	return a.side.type === b.side.type && aOid === bOid && a.path === b.path;
}

function sameSpans(a: LineSpan | undefined, b: LineSpan | undefined): boolean {
	if (a === undefined || b === undefined) return a === b;

	return a.first === b.first && a.last === b.last;
}

function sameVersion(a: FileVersion, b: FileVersion): boolean {
	return a.commit === b.commit && a.path === b.path && a.line === b.line;
}
