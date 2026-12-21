import type {
	CharacterHistory,
	FollowedMatch,
	PossibleMatch,
	Reading,
	SelectedCharacters,
} from "./character-history.js";
import { CommitFiles, type FilesRead } from "./commit-files.svelte.js";
import { errorMessage, reportErrorToast } from "./error-report.js";
import type {
	CharacterScope,
	FileChange,
	FileHistories,
	FileHistoryPage,
	HistoryScope,
	LineSpan,
	PressStart,
	PressStep,
} from "./file-history.js";
import { named } from "./file-history.js";
import { fileKey } from "./file-status.js";
import type { LineAuthor, Refusal } from "./line-author.js";
import { lineBeforeChange } from "./line-before-change.js";
import type { ShownFile, ShownLines } from "./shown-file.js";
import type { DiffHunk, FileDiff, RevisionFile } from "./types.js";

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
 *  shows, with the text selected where they selected some on its one line, or
 *  that side's whole file. */
export type PressTarget =
	| {
			readonly kind: "lines";
			readonly shown: ShownLines;
			readonly characters?: Omit<SelectedCharacters, "line">;
	  }
	| { readonly kind: "file"; readonly shown: ShownFile };

/** Where a press stands: under way, failed, refused for the file, or pressed,
 *  with the uncommitted changes it passed and the histories it lists: each
 *  commit's it reached below them, none where no commit holds the lines
 *  pressed, or the one trace of characters pressed. */
export type PressState =
	| { readonly status: "pressing" }
	| { readonly status: "failed"; readonly message: string }
	| { readonly status: "refused"; readonly reason: Refusal }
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
	/** The read that found what to press, which pressing again repeats. */
	readonly find?: () => Promise<PressTarget | PressAnswer>;
}

/** Why a press found nothing to follow, as the history says it. */
export type PressAnswer = Extract<
	PressState,
	{ readonly status: "failed" } | { readonly status: "refused" }
>;

const PRESSING: PressState = { status: "pressing" };

const PRESS_FAILURES: Record<PressTarget["kind"], string> = {
	lines: "Could not follow these lines",
	file: "Could not read where the file's history starts",
};

/** A history listed, with the press that reached it, where one did. */
interface Listed {
	readonly file: HistoryScope;
	readonly pressed: Press | null;
}

/** One version the reader read and the history listed beside it. */
interface Visited extends Listed {
	readonly version: FileVersion;
	/** Where the reader was when they followed another file of a commit into
	 *  its own history, which `backToFollowedFrom` returns to. */
	readonly followedFrom: Visited | null;
}

/** What the history showed when the reader left it to look at a commit
 *  elsewhere, for the reader to come back to as they left it. */
interface LeftHistory {
	/** The history listed, or null where the press listed none. */
	readonly file: HistoryScope | null;
	readonly changes: readonly FileChange[];
	readonly more: boolean;
	readonly trace: CharacterHistory | undefined;
	readonly read: boolean;
	readonly version: FileVersion | null;
	readonly back: readonly Visited[];
	readonly forward: readonly Visited[];
	readonly listedBefore: Listed | null;
	readonly followedFrom: Visited | null;
	readonly pressed: Press | null;
	readonly reopen: () => Promise<void>;
}

/**
 * A reader's visit to a file's history: the changes listed for one file, or for
 * a run of its lines, the version of the file they are reading, and the versions
 * they read before it.
 */
export class FileHistoryVisit {
	readonly #histories: FileHistories;
	#file = $state.raw<HistoryScope | null>(null);
	#changes = $state.raw<readonly FileChange[]>([]);
	#more = $state(false);
	#trace = $state.raw<CharacterHistory | undefined>(undefined);
	#status = $state.raw<HistoryStatus>({ status: "loading" });
	/** Counts the histories opened, so a page read for one the reader has left is dropped. */
	#listing = 0;
	#readingOlder: {
		readonly listing: number;
		readonly read: Promise<void>;
	} | null = null;
	#version = $state.raw<FileVersion | null>(null);
	#back = $state.raw<readonly Visited[]>([]);
	#forward = $state.raw<readonly Visited[]>([]);
	/** The history listed when the reader left the diff, which Back to diff lists again. */
	#listedBefore: Listed | null = null;
	#left = $state.raw<LeftHistory | null>(null);
	#followedFrom = $state.raw<Visited | null>(null);
	/** Counts the asks for the version before a change, so the answer to one
	 *  the reader asked again over is dropped. */
	#askedBefore = 0;
	readonly #changedFiles: CommitFiles<FileDiff>;
	readonly #filesAtStart: CommitFiles<RevisionFile>;
	#pressed = $state.raw<Press | null>(null);
	/** Counts the presses, so the answer to one the reader moved on from is dropped. */
	#pressing = 0;
	/** Counts the changes to the working tree, the index and HEAD, so a press
	 *  on one of them is current only until the next. */
	#localWorkChanges = $state(0);

	constructor(props: { histories: FileHistories }) {
		this.#histories = props.histories;
		this.#changedFiles = new CommitFiles({
			read: (commit) => props.histories.filesOf(commit),
			failure: "Could not list the commit's files",
		});
		this.#filesAtStart = new CommitFiles({
			read: (commit) => props.histories.filesAt(commit),
			failure: "Could not list the revision's files",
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

	/** The histories the press reached: the files at each commit it reached
	 *  with the lines pressed there, offered as a merge offers its parents, or
	 *  the trace of the characters pressed. */
	get starts(): readonly HistoryScope[] {
		const state = this.#pressed?.state;
		return state?.status === "pressed" ? state.starts : [];
	}

	/** Where the listed history stands among the starts, or -1 where it is not one of them. */
	get chosenStart(): number {
		return this.starts.findIndex((start) => sameFile(start, this.#file));
	}

	/** The uncommitted changes the press passed, newest first, while the history
	 *  listed is one it reached, or where it reached none. */
	get steps(): readonly PressStep[] {
		const state = this.#pressed?.state;
		if (state?.status !== "pressed") return [];
		if (state.starts.length > 0 && this.chosenStart < 0) return [];

		return state.steps;
	}

	/** Follows `target` through the uncommitted changes to the commits below
	 *  them, and lists the history of the first commit it reaches. */
	press(target: PressTarget): Promise<void> {
		if (
			target.kind === "lines" &&
			target.characters !== undefined &&
			target.shown.lines.first !== target.shown.lines.last
		)
			throw new Error("Characters are selected on one line");

		this.#followedFrom = null;
		return this.#press(target);
	}

	/** Presses what `find` reads, such as where the lines a comment is on sit
	 *  now, showing `asked` pressed while it reads, and why where it finds
	 *  nothing to press. A press made meanwhile wins over it. */
	async pressFound(
		asked: PressTarget,
		find: () => Promise<PressTarget | PressAnswer>,
	): Promise<void> {
		this.#followedFrom = null;
		const pressing = this.#begin(asked);
		const localWorkChanges = this.#localWorkChanges;
		let found: PressTarget | PressAnswer;
		try {
			found = await find();
		} catch (e) {
			found = {
				status: "failed",
				message: errorMessage(e, PRESS_FAILURES[asked.kind]),
			};
		}
		if (pressing !== this.#pressing) return;
		if ("kind" in found) return this.press(found);

		this.#pressed = { target: asked, state: found, localWorkChanges, find };
	}

	/** Lists another history the press reached. */
	chooseStart(at: number): Promise<void> {
		const start = this.starts[at];
		if (start === undefined || at === this.chosenStart)
			return Promise.resolve();

		return this.#list(start);
	}

	/** Presses `target`, then lists the first history it reaches. */
	async #press(target: PressTarget) {
		const pressing = this.#begin(target);
		const localWorkChanges = this.#localWorkChanges;

		let state: PressState;
		try {
			state = await this.#reach(target);
		} catch (e) {
			if (pressing !== this.#pressing) return;

			const message = errorMessage(e, PRESS_FAILURES[target.kind]);
			const state: PressState = { status: "failed", message };
			this.#pressed = { target, state, localWorkChanges };
			return;
		}
		if (pressing !== this.#pressing) return;

		this.#pressed = { target, state, localWorkChanges };
		const first = state.status === "pressed" ? state.starts[0] : undefined;
		if (first !== undefined) await this.#list(first);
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
		this.#file = null;
		this.#changes = [];
		this.#more = false;
		this.#trace = undefined;
		return pressing;
	}

	/** Forgets the press shown, and drops the answer to one under way, for a
	 *  history no press reached. */
	#dropPress(): void {
		this.#pressing++;
		this.#pressed = null;
	}

	async #reach(target: PressTarget): Promise<PressState> {
		if (target.kind === "file") {
			const starts = await this.#histories.fileStarts(target.shown);
			return { status: "pressed", steps: [], starts };
		}

		const { characters } = target;
		if (characters !== undefined) {
			const pressed = await this.#histories.pressCharacters(
				target.shown,
				characters.text,
			);
			if (pressed.status === "refused") return pressed;

			const traced: CharacterScope = {
				path: target.shown.path,
				pressed: {
					...characters,
					line: target.shown.lines.first,
					trail: pressed.trail,
				},
			};
			return { status: "pressed", steps: pressed.steps, starts: [traced] };
		}

		const pressed = await this.#histories.press(target.shown);
		if (pressed.status === "refused") return pressed;

		return {
			status: "pressed",
			steps: pressed.steps,
			starts: pressed.starts.map(startScope),
		};
	}

	get changes(): readonly FileChange[] {
		return this.#changes;
	}

	/** Where the history lists the changes to selected characters, the history
	 *  of each of them. */
	get trace(): CharacterHistory | undefined {
		return this.#trace;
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

	/** Where the version read stands among the listed changes, or -1 where it is not one of them. */
	get chosen(): number {
		const version = this.#version;
		if (version === null) return -1;

		return this.#changes.findIndex(
			(change) => change.commit === version.commit,
		);
	}

	get canStepOlder(): boolean {
		const chosen = this.chosen;
		return chosen >= 0 && (chosen < this.#changes.length - 1 || this.#more);
	}

	get canStepNewer(): boolean {
		return this.chosen > 0;
	}

	/** The files the commit of the version read changed, or null while the
	 *  reader reads the diff they came from. */
	get changedFiles(): FilesRead<FileDiff> | null {
		return this.#changedFiles.state;
	}

	get canStepNextFile(): boolean {
		const files = this.#listedFiles();
		return files.length > 0 && this.#shownFile(files) < files.length - 1;
	}

	get canStepPreviousFile(): boolean {
		return this.#shownFile(this.#listedFiles()) > 0;
	}

	/** Whether the version read is of the file the history lists, or of the
	 *  file it starts from while that history is read. */
	get showsListedFile(): boolean {
		const version = this.#version;
		const file = this.#file;
		if (version === null || file === null) return false;
		if (file.commit === version.commit && file.path === version.path)
			return true;

		return this.#changes[this.chosen]?.path === version.path;
	}

	/** The version of the file the reader followed the listed one from, which
	 *  `backToFollowedFrom` shows again, or null. */
	get followedFrom(): FileVersion | null {
		return this.#followedFrom?.version ?? null;
	}

	get canGoBack(): boolean {
		return this.#back.length > 0;
	}

	get canGoForward(): boolean {
		return this.#forward.length > 0;
	}

	/** The path of the file whose history the reader left to look at a commit
	 *  elsewhere, which `returnToHistory` shows again, or null. */
	get left(): string | null {
		const left = this.#left;
		if (left === null) return null;

		return left.file?.path ?? left.pressed?.target.shown.path ?? null;
	}

	/** Every file the revision the history starts from holds, or null until
	 *  they are asked for. */
	get filesAtStart(): FilesRead<RevisionFile> | null {
		return this.#filesAtStart.state;
	}

	/** Reads the files the revision the history starts from holds, for the
	 *  reader to choose another file's history from there. */
	listFilesAtStart(): Promise<void> {
		const file = this.#file;
		if (file?.commit === undefined) return Promise.resolve();

		return this.#filesAtStart.list(file.commit);
	}

	/** Reads them again, as after a read that failed. */
	retryFilesAtStart(): Promise<void> {
		const file = this.#file;
		if (file?.commit === undefined) return Promise.resolve();

		return this.#filesAtStart.retry(file.commit);
	}

	/** Lists the history of the file at `path` from the revision the listed
	 *  one starts from, and shows its newest version, as a visit Back returns
	 *  from while the reader reads a version. */
	async chooseFile(path: string): Promise<void> {
		const file = this.#file;
		if (file?.commit === undefined || path === file.path) return;

		const current = this.#visited();
		if (current === null) {
			this.#listedBefore = { file, pressed: this.#pressed };
		} else {
			this.#followedFrom = this.#listedFileIn(current);
			this.#back = [...this.#back, current];
			this.#forward = [];
		}

		const chosen = { commit: file.commit, path };
		await this.#list(chosen);

		const newest = this.#changes[0];
		if (this.#file !== chosen || newest === undefined) return;

		await this.#setVersion({
			commit: newest.commit,
			path: newest.path,
			line: null,
		});
	}

	/** Lists the changes `file` names from its commit back. */
	open(file: HistoryScope): Promise<void> {
		this.#followedFrom = null;
		this.#dropPress();
		return this.#list(file);
	}

	/** Lists `file`'s history from a first page already read. */
	#listRead(file: HistoryScope, page: FileHistoryPage): void {
		this.#listing++;
		this.#left = null;
		this.#file = file;
		this.#changes = page.changes;
		this.#more = page.more;
		this.#trace = page.trace;
		this.#status = { status: "ready" };
	}

	#list(file: HistoryScope): Promise<void> {
		this.#left = null;
		this.#file = file;
		this.#changes = [];
		this.#more = false;
		this.#trace = undefined;

		return this.#readPage(file, 0);
	}

	/** Lists the history of the listed characters again, following `reading`
	 *  where their trace meets `match`, after the readings already chosen. */
	followMatch(match: PossibleMatch, reading: Reading): Promise<void> {
		const file = this.#file;
		if (file?.pressed === undefined) return Promise.resolve();

		return this.#list({
			...file,
			chosen: [...(file.chosen ?? []), { match, reading }],
		});
	}

	/** Lists the history of the listed characters again, no longer following
	 *  the match `followed` names, nor any chosen after it. */
	stopAt(followed: FollowedMatch): Promise<void> {
		const file = this.#file;
		if (file?.pressed === undefined) return Promise.resolve();

		const chosen = file.chosen ?? [];
		const at = chosen.indexOf(followed.choice);
		if (at < 0) return Promise.resolve();

		return this.#list({ ...file, chosen: chosen.slice(0, at) });
	}

	/** Reads the listed file's history again, as after a read that failed, or
	 *  presses again where the press failed. */
	retry(): Promise<void> {
		const file = this.#file;
		if (file !== null) return this.#list(file);

		const pressed = this.#pressed;
		if (pressed?.state.status !== "failed") return Promise.resolve();
		if (pressed.find !== undefined)
			return this.pressFound(pressed.target, pressed.find);

		return this.#press(pressed.target);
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
			this.#trace = page.trace;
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

	/** Shows the change listed before the chosen one, reading older changes to reach it. */
	async older(): Promise<void> {
		const chosen = this.chosen;
		if (chosen < 0) return;

		if (chosen === this.#changes.length - 1) await this.loadOlder();
		const next = this.#changes[chosen + 1];
		if (next !== undefined) await this.show(next);
	}

	/** Shows the change listed after the chosen one. */
	newer(): Promise<void> {
		const next = this.#changes[this.chosen - 1];
		if (this.chosen > 0 && next !== undefined) return this.show(next);
		return Promise.resolve();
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

	/** Lists the history of the file shown from the commit it is read in, with
	 *  the version kept in place, where that file is not the one the history
	 *  lists. Keeps the way back to the listed file as the reader read it in
	 *  that commit. */
	follow(): Promise<void> {
		const current = this.#visited();
		if (current === null || this.showsListedFile) return Promise.resolve();

		this.#followedFrom = this.#listedFileIn(current);
		this.#back = [...this.#back, current];
		this.#forward = [];
		const { commit, path } = current.version;
		return this.#list({ commit, path });
	}

	/** Shows the file at `path` as the commit of the version read left it, and
	 *  lists its history from that commit, as `follow` does. */
	async followFile(path: string): Promise<void> {
		const shown = this.showFile(path);
		await Promise.all([shown, this.follow()]);
	}

	/** Shows again the version of the file the reader followed the listed one
	 *  from, with that file's history listed, as a visit Back returns from. */
	backToFollowedFrom(): Promise<void> {
		const followed = this.#followedFrom;
		const current = this.#visited();
		if (followed === null || current === null) return Promise.resolve();

		this.#back = [...this.#back, current];
		this.#forward = [];
		return this.#return(followed);
	}

	/** The listed file in the commit of `current`'s version, at the line the
	 *  reader last read it at there, which is `current` where that is the
	 *  listed file. A version not yet among the listed changes is in the commit
	 *  the history is being read from. */
	#listedFileIn(current: Visited): Visited {
		const { commit } = current.version;
		const path = this.#changes[this.chosen]?.path ?? current.file.path;
		if (current.version.path === path) return current;

		const read = this.#back.findLast(
			(visited) =>
				sameFile(visited.file, current.file) &&
				visited.version.commit === commit &&
				visited.version.path === path,
		);
		return read ?? { ...current, version: { commit, path, line: null } };
	}

	/** Shows the commit that last changed the credited line, at that line, with the
	 *  file's history from that commit unless the listed one holds it. */
	async showLastChange(author: LineAuthor): Promise<void> {
		const listed = this.#visit({
			commit: author.commit,
			path: author.sourcePath,
			line: author.sourceLine,
		});
		if (this.#file !== null && this.chosen >= 0) return listed;

		this.#dropPress();
		await Promise.all([
			listed,
			this.#list({ commit: author.commit, path: author.sourcePath }),
		]);
	}

	/** Shows the version of the file before the commit that last changed the
	 *  credited line, at the line that stood there in its place, with the file's
	 *  history from that version unless the listed one holds it. Stays where it is
	 *  for a commit with no version before it, and where the reader moved on
	 *  before the answer came. */
	async showBeforeChange(author: LineAuthor): Promise<void> {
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

		const shown = this.#visit({
			commit: newest.commit,
			path: newest.path,
			line: lineBeforeChange(hunks, author.sourceLine),
		});
		if (this.chosen < 0) {
			this.#dropPress();
			this.#listRead(before, page);
		}
		await shown;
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

	/** Returns to the version read before this one. */
	back(): Promise<void> {
		const previous = this.#back.at(-1);
		const current = this.#visited();
		if (previous === undefined || current === null) return Promise.resolve();

		this.#back = this.#back.slice(0, -1);
		this.#forward = [...this.#forward, current];
		return this.#return(previous);
	}

	/** Goes again to the version the reader came back from. */
	forward(): Promise<void> {
		const next = this.#forward.at(-1);
		const current = this.#visited();
		if (next === undefined || current === null) return Promise.resolve();

		this.#forward = this.#forward.slice(0, -1);
		this.#back = [...this.#back, current];
		return this.#return(next);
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
		if (sameFile(listed.file, this.#file)) return Promise.resolve();

		return this.#list(listed.file);
	}

	/** Closes the history, and ends the visit on the diff the reader came from. */
	close(): void {
		this.#endVisit();
		this.#dropPress();
		this.#listing++;
		this.#file = null;
		this.#changes = [];
		this.#more = false;
		this.#trace = undefined;
	}

	/** Closes the history and keeps what it showed, for `returnToHistory` to
	 *  bring back over what `reopen` opens again: the diff it lay over, which the
	 *  reader closes on the way out. */
	leave(reopen: () => Promise<void>): void {
		const file = this.#file;
		if (file === null && this.#pressed === null) return;

		const left = {
			file,
			changes: this.#changes,
			more: this.#more,
			trace: this.#trace,
			read: this.#status.status === "ready",
			version: this.#version,
			back: this.#back,
			forward: this.#forward,
			listedBefore: this.#listedBefore,
			followedFrom: this.#followedFrom,
			pressed: this.#pressed,
			reopen,
		};
		this.close();
		this.#left = left;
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
		this.#back = left.back;
		this.#forward = left.forward;
		this.#listedBefore = left.listedBefore;
		this.#followedFrom = left.followedFrom;
		const { file, pressed } = left;
		if (pressed?.state.status === "pressing") {
			await this.#press(pressed.target);
			return;
		}

		this.#pressed = pressed;
		if (file === null) return;

		if (!left.read) {
			await Promise.all([files, this.#list(file)]);
			return;
		}

		this.#listRead(file, left);
		await files;
	}

	/** Forgets the history the reader left, so nothing offers the way back to it. */
	dropReturn(): void {
		this.#left = null;
	}

	#visit(version: FileVersion): Promise<void> {
		const current = this.#visited();
		if (current !== null && sameVersion(current.version, version))
			return this.#changedFiles.list(version.commit);

		if (this.#version === null && this.#file !== null)
			this.#listedBefore = { file: this.#file, pressed: this.#pressed };
		if (current !== null) this.#back = [...this.#back, current];
		this.#forward = [];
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

	#visited(): Visited | null {
		const file = this.#file;
		const version = this.#version;
		if (file === null || version === null) return null;

		const pressed = this.#pressed;
		return { file, pressed, version, followedFrom: this.#followedFrom };
	}

	/** Shows `visited` again, with the press that reached its history as the
	 *  reader saw it then. */
	async #return(visited: Visited): Promise<void> {
		const files = this.#setVersion(visited.version);
		this.#followedFrom = visited.followedFrom;
		this.#dropPress();
		this.#pressed = visited.pressed;
		if (sameFile(visited.file, this.#file)) return files;

		await Promise.all([files, this.#list(visited.file)]);
	}

	#endVisit(): void {
		void this.#setVersion(null);
		this.#back = [];
		this.#forward = [];
		this.#listedBefore = null;
		this.#followedFrom = null;
	}
}

function sameFile(a: HistoryScope, b: HistoryScope | null): boolean {
	if (b === null || a.path !== b.path) return false;
	if (a.pressed !== undefined || b.pressed !== undefined)
		return (
			a.pressed?.trail === b.pressed?.trail &&
			a.pressed?.line === b.pressed?.line &&
			a.pressed?.from === b.pressed?.from &&
			a.pressed?.to === b.pressed?.to
		);

	return a.commit === b.commit && sameSpans(a.lines, b.lines);
}

/** The history a press lists from `start`: the block of lines the start holds,
 *  or the whole file there. */
function startScope(start: PressStart): HistoryScope {
	const file = named({ commit: start.commit, path: start.path }, start.branch);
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
		a.shown.ignoreWhitespace === b.shown.ignoreWhitespace &&
		a.characters?.from === b.characters?.from &&
		a.characters?.to === b.characters?.to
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
