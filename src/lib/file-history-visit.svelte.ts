import type { FileDiff } from "./command-replies.js";
import type { FilesRead } from "./commit-files.svelte.js";
import { reportErrorToast } from "./error-report.js";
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
import type { ShownFile } from "./shown-file.js";
import { versionBefore } from "./version-before.js";
import {
	type FileVersion,
	sameVersion,
	VersionOnShow,
} from "./version-on-show.svelte.js";

/** The diff a history was pressed from, named as `diff` names the one on show,
 *  and the listed change it shows, or null where it shows no commit's. */
interface PressedDiff {
	readonly name: string;
	readonly change: string | null;
}

/** The history listed when the reader left the diff, with the press that
 *  reached it, where one did, and what the diff it was pressed from shows. */
interface ListedBefore {
	readonly scope: HistoryScope;
	readonly press: Press | null;
	readonly diff: PressedDiff | null;
}

/** What the history showed when the reader left it to look at a commit
 *  elsewhere, for the reader to come back to as they left it. */
interface KeptHistory {
	/** The history listed, or null where the press listed none. */
	readonly listed: ListedHistory | null;
	readonly version: FileVersion | null;
	readonly listedBefore: ListedBefore | null;
	readonly press: Press | null;
	readonly diff: PressedDiff | null;
	readonly reopen: () => Promise<void>;
}

/**
 * A reader's visit to a file's history: the changes listed for one file, or for
 * a run of its lines, the version of the file they are reading, and the
 * history listed when they left the diff.
 */
export class FileHistoryVisit {
	readonly #histories: FileHistories;
	readonly #diffOnShow: () => string | null;
	readonly #listing: HistoryListing;
	readonly #press: HistoryPress;
	readonly #reading: VersionOnShow;
	#diff = $state.raw<PressedDiff | null>(null);
	#kept = $state.raw<KeptHistory | null>(null);
	/** What Back to diff lists again. */
	#listedBefore: ListedBefore | null = null;
	/** Counts the asks for the version before a change, so the answer to one
	 *  the reader asked again over is dropped. */
	#askedBefore = 0;

	constructor(props: {
		histories: FileHistories;
		/** Names the diff on show, or null while there is none, so the history
		 *  marks the change it shows only while it is the one pressed from. */
		diff: () => string | null;
	}) {
		this.#histories = props.histories;
		this.#diffOnShow = props.diff;
		this.#listing = new HistoryListing(props.histories);
		this.#press = new HistoryPress(props.histories);
		this.#reading = new VersionOnShow(props.histories);
	}

	/** Whether the history is open: a file's history listed, or a press shown. */
	get shown(): boolean {
		return this.pressed !== null || this.file !== null;
	}

	/** The file whose history is listed, with the lines it follows where it
	 *  follows a run of them, or null while no history is open. */
	get file(): HistoryScope | null {
		return this.#listing.scope;
	}

	get changes(): readonly FileChange[] {
		return this.#listing.changes;
	}

	/** Whether changes older than the listed ones follow them. */
	get more(): boolean {
		return this.#listing.more;
	}

	/** Where the read of the listed history stands, or null while none is
	 *  listed. */
	get status(): HistoryStatus | null {
		return this.#listing.status;
	}

	/** The press the history shows, or null where none was made. */
	get pressed(): Press | null {
		return this.#press.current;
	}

	/** Whether the press the history shows is the one `target` names, made
	 *  since the side it was made on last changed. */
	presses(target: PressTarget): boolean {
		return this.#press.isOf(target);
	}

	/** Records that the working tree, the index or HEAD changed, so a press
	 *  made on one of them before is no longer the one pressing again makes. */
	localWorkChanged(): void {
		this.#press.localWorkChanged();
	}

	/** The history the press reached that the history lists, or undefined
	 *  where it lists none the press reached. */
	get reached(): HistoryScope | undefined {
		return this.#press.starts.find((start) => this.#listing.lists(start));
	}

	/** The uncommitted changes the press passed, newest first, while the history
	 *  listed is one it reached, or where it reached none. */
	get steps(): readonly PressStep[] {
		const { starts, steps } = this.#press;
		return starts.length === 0 || this.reached !== undefined ? steps : [];
	}

	/** The version the reader reads, or null while they read the diff they came from. */
	get version(): FileVersion | null {
		return this.#reading.version;
	}

	/** The files the commit of the version read changed, or null while the
	 *  reader reads the diff they came from. */
	get changedFiles(): FilesRead<FileDiff> | null {
		return this.#reading.commitFiles;
	}

	/** Where the version read, or the diff the history was pressed from while the
	 *  reader reads it, stands among the listed changes, or -1 where it is not
	 *  one of them. */
	get chosen(): number {
		const commit =
			this.version === null ? this.#pressedDiff?.change : this.version.commit;

		return commit == null ? -1 : this.#listing.indexOf(commit);
	}

	/** The change `chosen` places, or null where it places none. */
	get chosenChange(): FileChange | null {
		return this.changes[this.chosen] ?? null;
	}

	/** Whether the reader reads the diff the history was pressed from, and that
	 *  diff shows work no commit holds. */
	get onUncommitted(): boolean {
		return this.version === null && this.fromUncommitted;
	}

	/** Whether the history was pressed from a diff of work no commit holds,
	 *  which `showUncommitted` returns to. */
	get fromUncommitted(): boolean {
		return this.#pressedDiff?.change === null;
	}

	/** Whether the version read is of the file the history lists, or of the
	 *  file it starts from while that history is read. */
	get showsListedFile(): boolean {
		const { version, file } = this;
		if (version === null) return false;
		if (file === null) return this.#pressingFor(version);
		if (file.commit === version.commit && file.path === version.path)
			return true;

		return this.chosenChange?.path === version.path;
	}

	/** Follows `target` through the uncommitted changes to the commits below
	 *  them, and lists the history of the commit it reaches, where it reaches
	 *  one. Lines a merge brought from several commits list none, since no one
	 *  history holds them. */
	async press(target: PressTarget): Promise<void> {
		await this.#pressFrom(this.#diffRead, target, null);
	}

	/** Reads the listed file's history again, as after a read that failed, or
	 *  presses again where the press failed. */
	async retry(): Promise<void> {
		if (this.file !== null) return this.#listing.list(this.file);
		if (this.pressed?.state.status !== "failed") return;

		await this.press(this.pressed.target);
	}

	/** Lists the changes older than the listed ones. */
	loadOlder(): Promise<void> {
		return this.#listing.loadOlder();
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
		if (chosen < 0 && this.version !== null) return;

		if (chosen === this.changes.length - 1) await this.loadOlder();
		const next = this.changes[chosen + 1];
		if (next !== undefined) await this.show(next);
	}

	/** Shows the change listed after the chosen one, or the uncommitted work the
	 *  history was pressed from after the newest. */
	async newer(): Promise<void> {
		const chosen = this.chosen;
		if (chosen === 0) this.showUncommitted();
		if (chosen > 0) await this.show(this.changes[chosen - 1]);
	}

	/** Shows the diff of uncommitted work the history was pressed from again,
	 *  with the history still listed. */
	showUncommitted(): void {
		if (this.fromUncommitted) this.#endVisit();
	}

	/** Shows the file at `path` as the commit of the version read left it, from
	 *  its top, with the history still listing the file it lists. */
	async showFile(path: string): Promise<void> {
		if (this.version === null) return;

		await this.#visit({ commit: this.version.commit, path, line: null });
	}

	/** Shows the file the commit changed that is listed after the one shown. */
	nextFile(): Promise<void> {
		return this.#showFileBeside(1);
	}

	/** Shows the file the commit changed that is listed before the one shown. */
	previousFile(): Promise<void> {
		return this.#showFileBeside(-1);
	}

	/** Reads again the files the commit of the version read changed, as after a
	 *  read that failed. */
	retryChangedFiles(): Promise<void> {
		return this.#reading.retryCommitFiles();
	}

	/** Lists the history of the file shown, with the version kept in place, where
	 *  that file is not the one the history lists. */
	async follow(): Promise<void> {
		const { version, file } = this;
		if (version === null || file === null || this.showsListedFile) return;

		const { commit, path } = version;
		const shown: ShownFile = { side: { type: "commit", oid: commit }, path };
		await this.#pressFrom(null, { kind: "file", shown }, commit);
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
			if (!movedOn())
				reportErrorToast(e, "Could not read the file before this change");
			return;
		}
		if (movedOn() || before === null) return;

		await this.#showIn(shown, before);
	}

	/** Ends the visit on the diff the reader came from, with the history they had listed then. */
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

	/** Closes the history, and ends the visit on the diff the reader came from. */
	close(): void {
		this.#endVisit();
		this.#press.drop();
		this.#listing.clear();
		this.#diff = null;
	}

	/** Closes the history and keeps what it showed, for `returnToHistory` to
	 *  bring back over what `reopen` opens again: the diff it lay over, which the
	 *  reader closes on the way out. */
	leave(reopen: () => Promise<void>): void {
		if (!this.shown) return;

		const kept: KeptHistory = {
			listed: this.#listing.listed,
			version: this.version,
			listedBefore: this.#listedBefore,
			press: this.pressed,
			diff: this.#diff,
			reopen,
		};
		this.close();
		this.#kept = kept;
	}

	/** Whether the reader left a history that `returnToHistory` shows again. */
	get canReturn(): boolean {
		return this.#kept !== null;
	}

	/** Drops the history the reader left, once they came to the graph from
	 *  somewhere else since. */
	forgetLeft(): void {
		this.#kept = null;
	}

	/** Opens again what the history lay over, then shows what the history
	 *  showed when the reader left it, with the pages they had read, reading the
	 *  history again only where it had not been read, and pressing again where
	 *  the reader left a press under way. */
	async returnToHistory(): Promise<void> {
		const kept = this.#kept;
		if (kept === null) return;

		this.#kept = null;
		await kept.reopen();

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

	/** The diff the history was pressed from, while it is still the one the
	 *  versions lie over. */
	get #pressedDiff(): PressedDiff | null {
		const diff = this.#diff;
		return diff !== null && diff.name === this.#diffOnShow() ? diff : null;
	}

	/** The name of the diff the reader reads, or null while they read a version. */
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

	/** Presses `target` from `diff`, where the reader pressed from one, in place
	 *  of any history listed. Then lists the history it reaches where it reaches
	 *  one, down to `change`, or to the change the side pressed on shows. Answers
	 *  null where the reader moved on before the press was answered. */
	async #pressFrom(
		diff: string | null,
		target: PressTarget,
		change: string | null,
	): Promise<Press | null> {
		this.#listing.clear();
		this.#kept = null;
		this.#diff = null;
		const answered = await this.#press.make(target);
		if (answered === null) return null;

		const { press, change: shown } = answered;
		if (press.state.status === "failed") return press;

		if (diff !== null) this.#diff = { name: diff, change: shown };
		const { starts } = this.#press;
		if (starts.length !== 1) return press;

		// A line history may never list the commit it was pressed on, so it is
		// read no further than its first page to find it.
		await this.#list(
			starts[0],
			change ?? (target.kind === "file" ? shown : null),
		);
		return press;
	}

	/** Lists `scope`'s history, down to `change` where there is one to reach. */
	#list(scope: HistoryScope, change: string | null): Promise<void> {
		return change === null
			? this.#listing.list(scope)
			: this.#listing.listDownTo(scope, change);
	}

	/** Shows `version` in the history of `shown`, the file it was reached from,
	 *  unless the listed history holds it. A line copied from another file came
	 *  from a commit that history does not hold, and lists that file's instead. */
	async #showIn(shown: ShownFile, version: FileVersion): Promise<void> {
		const diff = this.#diffRead;
		const visited = this.#visit(version);
		if (this.chosen >= 0) return visited;

		const target: PressTarget = { kind: "file", shown };
		const [press] = await Promise.all([
			this.#pressFrom(diff, target, version.commit),
			visited,
		]);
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

	/** Shows `version`, and remembers the history listed over the diff where the
	 *  reader leaves the diff for it. */
	#visit(version: FileVersion): Promise<void> {
		if (this.version === null && this.file !== null)
			this.#listedBefore = {
				scope: this.file,
				press: this.pressed,
				diff: this.#diff,
			};

		return this.#reading.show(version);
	}

	#endVisit(): void {
		this.#reading.clear();
		this.#listedBefore = null;
	}
}
