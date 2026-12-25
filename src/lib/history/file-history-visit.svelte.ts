import type { FileStatus } from "../command-replies.js";
import { reportErrorToast } from "../error-report.js";
import type { FilesRead } from "../files/commit-files.svelte.js";
import type { FileKey } from "../files/file-status.js";
import type { ShownFile } from "../files/shown-file.js";
import type {
	FileChange,
	FileHistories,
	HistoryScope,
	PressStep,
} from "./file-history.js";
import {
	HistoryListing,
	type HistoryStatus,
	type ListedHistory,
} from "./history-listing.svelte.js";
import {
	HistoryPress,
	type Press,
	type PressTarget,
} from "./history-press.svelte.js";
import type { LineAuthor } from "./line-author.js";
import { versionBefore } from "./version-before.js";
import {
	type FileVersion,
	sameVersion,
	VersionOnShow,
} from "./version-on-show.svelte.js";

interface PressedDiff {
	readonly name: string;
	readonly change: string | null;
}

interface ListedBefore {
	readonly scope: HistoryScope;
	readonly press: Press | null;
	readonly diff: PressedDiff | null;
}

export interface KeptHistory {
	readonly listed: ListedHistory | null;
	readonly version: FileVersion | null;
	readonly listedBefore: ListedBefore | null;
	readonly press: Press | null;
	readonly diff: PressedDiff | null;
}

export class FileHistoryVisit {
	readonly #histories: FileHistories;
	readonly #diffOnShow: () => string | null;
	readonly #listing: HistoryListing;
	readonly #press: HistoryPress;
	readonly #reading: VersionOnShow;
	#diff = $state.raw<PressedDiff | null>(null);
	#listedBefore: ListedBefore | null = null;
	/** Counts the asks for the version before a change, so the answer to one
	 *  the reader asked again over is dropped. */
	#askedBefore = 0;

	constructor(props: {
		histories: FileHistories;
		diff: () => string | null;
	}) {
		this.#histories = props.histories;
		this.#diffOnShow = props.diff;
		this.#listing = new HistoryListing(props.histories);
		this.#press = new HistoryPress(props.histories);
		this.#reading = new VersionOnShow(props.histories);
	}

	get shown(): boolean {
		return this.pressed !== null || this.file !== null;
	}

	get file(): HistoryScope | null {
		return this.#listing.scope;
	}

	get changes(): readonly FileChange[] {
		return this.#listing.changes;
	}

	get more(): boolean {
		return this.#listing.more;
	}

	get status(): HistoryStatus | null {
		return this.#listing.status;
	}

	get pressed(): Press | null {
		return this.#press.current;
	}

	presses(target: PressTarget): boolean {
		return this.#press.isOf(target);
	}

	/** A press made on the working tree, the index or HEAD before it changed
	 *  is no longer the one pressing again makes. */
	localWorkChanged(): void {
		this.#press.localWorkChanged();
	}

	get reached(): HistoryScope | undefined {
		return this.#press.starts.find((start) => this.#listing.lists(start));
	}

	get steps(): readonly PressStep[] {
		const { starts, steps } = this.#press;
		return starts.length === 0 || this.reached !== undefined ? steps : [];
	}

	get version(): FileVersion | null {
		return this.#reading.version;
	}

	get changedFiles(): FilesRead<FileStatus> | null {
		return this.#reading.commitFiles;
	}

	get chosen(): number {
		const commit =
			this.version === null ? this.#pressedDiff?.change : this.version.commit;

		return commit == null ? -1 : this.#listing.indexOf(commit);
	}

	get chosenChange(): FileChange | null {
		return this.changes[this.chosen] ?? null;
	}

	get onUncommitted(): boolean {
		return this.version === null && this.fromUncommitted;
	}

	get fromUncommitted(): boolean {
		return this.#pressedDiff?.change === null;
	}

	get showsListedFile(): boolean {
		const { version, file } = this;
		if (version === null) return false;
		if (file === null) return this.#pressingFor(version);
		if (file.commit === version.commit && file.path === version.path) {
			return true;
		}

		return this.chosenChange?.path === version.path;
	}

	/** Lines a merge brought from several commits list no history, since no
	 *  one history holds them. */
	async press(target: PressTarget): Promise<void> {
		await this.#pressFrom(this.#diffRead, target, null);
	}

	async retry(): Promise<void> {
		if (this.file !== null) return this.#listing.list(this.file);
		if (this.pressed?.state.status !== "failed") return;

		await this.press(this.pressed.target);
	}

	loadOlder(): Promise<void> {
		return this.#listing.loadOlder();
	}

	show(change: FileChange): Promise<void> {
		const lines = change.lines ?? [];
		const opening = lines.find((line) => line.written) ?? lines[0];

		return this.#visit({
			commit: change.commit,
			path: change.path,
			line: opening?.number ?? null,
		});
	}

	async older(): Promise<void> {
		const chosen = this.chosen;
		if (chosen < 0 && this.version !== null) return;

		if (chosen === this.changes.length - 1) await this.loadOlder();
		const next = this.changes[chosen + 1];
		if (next !== undefined) await this.show(next);
	}

	async newer(): Promise<void> {
		const chosen = this.chosen;
		if (chosen === 0) this.showUncommitted();
		if (chosen > 0) await this.show(this.changes[chosen - 1]);
	}

	showUncommitted(): void {
		if (this.fromUncommitted) this.#endVisit();
	}

	async showFile(path: FileKey): Promise<void> {
		if (this.version === null) return;

		await this.#visit({ commit: this.version.commit, path, line: null });
	}

	nextFile(): Promise<void> {
		return this.#showFileBeside(1);
	}

	previousFile(): Promise<void> {
		return this.#showFileBeside(-1);
	}

	retryChangedFiles(): Promise<void> {
		return this.#reading.retryCommitFiles();
	}

	async follow(): Promise<void> {
		const { version, file } = this;
		if (version === null || file === null || this.showsListedFile) return;

		const { commit, path } = version;
		const shown: ShownFile = { side: { type: "commit", oid: commit }, path };
		await this.#pressFrom(null, { kind: "file", shown }, commit);
	}

	async followFile(path: FileKey): Promise<void> {
		const shown = this.showFile(path);
		await Promise.all([shown, this.follow()]);
	}

	showLastChange(author: LineAuthor, shown: ShownFile): Promise<void> {
		return this.#showIn(shown, {
			commit: author.commit,
			path: author.sourcePath,
			line: author.sourceLine,
		});
	}

	async showBeforeChange(author: LineAuthor, shown: ShownFile): Promise<void> {
		if (author.before === null) return;

		const asked = ++this.#askedBefore;
		const { version, file } = this;
		const movedOn = () =>
			asked !== this.#askedBefore ||
			version !== this.version ||
			file !== this.file;

		let before: FileVersion | null;
		try {
			before = await versionBefore(this.#histories, author, author.before);
		} catch (e) {
			if (!movedOn()) {
				reportErrorToast(e, "Could not read the file before this change");
			}
			return;
		}
		if (movedOn() || before === null) return;

		await this.#showIn(shown, before);
	}

	async backToDiff(): Promise<void> {
		const before = this.#listedBefore;
		if (before === null) {
			this.close();
			return;
		}

		this.#endVisit();
		this.#press.restore(before.press);
		this.#diff = before.diff;
		if (this.#listing.lists(before.scope)) return;

		await this.#list(before.scope, before.diff?.change ?? null);
	}

	close(): void {
		this.#endVisit();
		this.#press.drop();
		this.#listing.clear();
		this.#diff = null;
	}

	get kept(): KeptHistory | null {
		if (!this.shown && this.version === null) return null;

		return {
			listed: this.#listing.listed,
			version: this.version,
			listedBefore: this.#listedBefore,
			press: this.pressed,
			diff: this.#diff,
		};
	}

	async resume(kept: KeptHistory): Promise<void> {
		const files =
			kept.version === null ? undefined : this.#reading.show(kept.version);
		this.#listedBefore = kept.listedBefore;
		if (kept.press?.state.status === "pressing") {
			await this.press(kept.press.target);
			return;
		}

		this.#press.restore(kept.press);
		this.#diff = kept.diff;
		if (kept.listed === null) return;

		await this.#listing.restore(kept.listed);
		await files;
	}

	get #pressedDiff(): PressedDiff | null {
		const diff = this.#diff;
		return diff !== null && diff.name === this.#diffOnShow() ? diff : null;
	}

	get #diffRead(): string | null {
		return this.version === null ? this.#diffOnShow() : null;
	}

	#pressingFor(version: FileVersion): boolean {
		if (this.pressed?.state.status !== "pressing") return false;

		const { side, path } = this.pressed.target.shown;
		return (
			side.type === "commit" &&
			side.oid === version.commit &&
			path === version.path
		);
	}

	async #pressFrom(
		diff: string | null,
		target: PressTarget,
		change: string | null,
	): Promise<Press | null> {
		this.#listing.clear();
		this.#diff = null;
		const answered = await this.#press.make(target);
		if (answered === null) return null;

		const { press, change: shown } = answered;
		if (press.state.status === "failed") return press;

		if (diff !== null) this.#diff = { name: diff, change: shown };
		const starts = this.#press.starts;
		if (starts.length !== 1) return press;

		// A line history may never list the commit it was pressed on, so it is
		// read no further than its first page to find it.
		await this.#list(
			starts[0],
			change ?? (target.kind === "file" ? shown : null),
		);
		return press;
	}

	#list(scope: HistoryScope, change: string | null): Promise<void> {
		return change === null
			? this.#listing.list(scope)
			: this.#listing.listDownTo(scope, change);
	}

	/** A line copied from another file came from a commit the listed history
	 *  does not hold, and lists that file's instead. */
	async #showIn(shown: ShownFile, version: FileVersion): Promise<void> {
		const diff = this.#diffRead;
		const visited = this.#visit(version);
		if (this.chosen >= 0) return visited;

		const target: PressTarget = { kind: "file", shown };
		const answers = await Promise.all([
			this.#pressFrom(diff, target, version.commit),
			visited,
		]);
		const press = answers[0];
		const stays =
			press !== null &&
			press === this.pressed &&
			this.version !== null &&
			sameVersion(this.version, version);
		if (!stays || this.chosen >= 0) return;

		this.#press.drop();
		await this.#listing.list({ commit: version.commit, path: version.path });
	}

	async #showFileBeside(step: 1 | -1): Promise<void> {
		const path = this.#reading.fileBeside(step);
		if (path !== null) await this.showFile(path);
	}

	#visit(version: FileVersion): Promise<void> {
		if (this.version === null && this.file !== null) {
			this.#listedBefore = {
				scope: this.file,
				press: this.pressed,
				diff: this.#diff,
			};
		}

		return this.#reading.show(version);
	}

	#endVisit(): void {
		this.#reading.clear();
		this.#listedBefore = null;
	}
}
