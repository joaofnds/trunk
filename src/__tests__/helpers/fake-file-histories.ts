import type { CharacterHistory } from "../../lib/character-history.js";
import type {
	FileAtCommit,
	FileChange,
	FileHistories,
	FileHistoryPage,
	HistoryScope,
	Pressed,
	PressedCharacters,
} from "../../lib/file-history.js";
import type { ShownFile, ShownLines } from "../../lib/shown-file.js";
import type {
	DiffHunk,
	DiffStatus,
	FileDiff,
	RevisionFile,
} from "../../lib/types.js";

interface Asked {
	readonly file: HistoryScope;
	readonly skip: number;
}

/** Histories it was seeded with, served `pageSize` changes at a time, each page
 *  with the trace of characters seeded for its scope, and every page it was
 *  asked for. Held reads wait until the test lets them go. It lists
 *  the files of the commits it was seeded with, and every commit it was asked
 *  about, and holds those reads apart from the pages. It lists the files the
 *  revisions it was seeded with hold, and holds those reads apart as well. A
 *  file's hunks between two commits are the ones it was seeded with, and none
 *  where it was not, as for a file whose text reads the same. A press answers
 *  what it was seeded with for those lines, and a press it was not seeded for
 *  passes no change and reaches no commit. A file's starts are the ones it was
 *  seeded with, and none where it was not. A press on drawn text answers what
 *  it was seeded with for that line and text, and fails where it was not
 *  seeded, as no press answers drawn text without a trail. Presses and starts
 *  wait while reads are held, as pages do. */
export class FakeFileHistories implements FileHistories {
	readonly asked: Asked[] = [];
	readonly askedFiles: string[] = [];
	readonly askedFilesAt: string[] = [];
	pageSize = 100;
	readonly #histories = new Map<string, readonly FileChange[]>();
	readonly #traces = new Map<string, CharacterHistory>();
	readonly #failures = new Map<string, string>();
	#held: (() => void)[] | null = null;
	readonly #files = new Map<string, readonly FileDiff[]>();
	readonly #filesFailures = new Map<string, string>();
	#heldFiles: (() => void)[] | null = null;
	readonly #filesAt = new Map<string, readonly RevisionFile[]>();
	readonly #filesAtFailures = new Map<string, string>();
	#heldFilesAt: (() => void)[] | null = null;
	readonly #hunks = new Map<string, readonly DiffHunk[]>();
	readonly askedPresses: ShownLines[] = [];
	readonly askedStarts: ShownFile[] = [];
	readonly #presses = new Map<string, Pressed | Error>();
	readonly askedCharacterPresses: { shown: ShownLines; drawn: string }[] = [];
	readonly #characterPresses = new Map<string, PressedCharacters | Error>();
	readonly #starts = new Map<string, readonly FileAtCommit[] | Error>();

	seedPress(shown: ShownLines, pressed: Pressed): void {
		this.#presses.set(pressKeyOf(shown), pressed);
	}

	failPress(shown: ShownLines, message: string): void {
		this.#presses.set(pressKeyOf(shown), new Error(message));
	}

	seedCharacterPress(
		shown: ShownLines,
		drawn: string,
		pressed: PressedCharacters,
	): void {
		this.#characterPresses.set(characterPressKeyOf(shown, drawn), pressed);
	}

	failCharacterPress(shown: ShownLines, drawn: string, message: string): void {
		this.#characterPresses.set(
			characterPressKeyOf(shown, drawn),
			new Error(message),
		);
	}

	seedStarts(shown: ShownFile, starts: readonly FileAtCommit[]): void {
		this.#starts.set(startsKeyOf(shown), starts);
	}

	failStarts(shown: ShownFile, message: string): void {
		this.#starts.set(startsKeyOf(shown), new Error(message));
	}

	seed(file: HistoryScope, changes: readonly FileChange[]): void {
		this.#histories.set(keyOf(file), changes);
	}

	seedTrace(file: HistoryScope, trace: CharacterHistory): void {
		this.#traces.set(keyOf(file), trace);
	}

	failOn(file: HistoryScope, message: string): void {
		this.#failures.set(keyOf(file), message);
	}

	/** Makes every read from now on wait for `release`. */
	hold(): void {
		this.#held ??= [];
	}

	/** Answers the held reads in the order they were asked. */
	release(): void {
		const held = this.#held ?? [];
		this.#held = null;
		for (const answer of held) answer();
	}

	/** Answers the last read asked, and keeps holding the rest. */
	releaseLatest(): void {
		this.#held?.pop()?.();
	}

	/** Answers the held reads, the last one asked first. */
	releaseLatestFirst(): void {
		const held = this.#held ?? [];
		this.#held = null;
		for (const answer of held.reverse()) answer();
	}

	seedFiles(commit: string, files: readonly FileDiff[]): void {
		this.#files.set(commit, files);
	}

	failFilesOf(commit: string, message: string): void {
		this.#filesFailures.set(commit, message);
	}

	/** Makes every read of a commit's files from now on wait for `releaseFilesLatestFirst`. */
	holdFiles(): void {
		this.#heldFiles ??= [];
	}

	/** Answers the held reads of a commit's files, the last one asked first. */
	releaseFilesLatestFirst(): void {
		const held = this.#heldFiles ?? [];
		this.#heldFiles = null;
		for (const answer of held.reverse()) answer();
	}

	seedFilesAt(commit: string, files: readonly RevisionFile[]): void {
		this.#filesAt.set(commit, files);
	}

	failFilesAt(commit: string, message: string): void {
		this.#filesAtFailures.set(commit, message);
	}

	/** Makes every read of a revision's files from now on wait for `releaseFilesAt`. */
	holdFilesAt(): void {
		this.#heldFilesAt ??= [];
	}

	/** Answers the held reads of a revision's files in the order they were asked. */
	releaseFilesAt(): void {
		const held = this.#heldFilesAt ?? [];
		this.#heldFilesAt = null;
		for (const answer of held) answer();
	}

	seedHunks(
		base: string,
		file: FileAtCommit,
		hunks: readonly DiffHunk[],
	): void {
		this.#hunks.set(hunksKeyOf(base, file), hunks);
	}

	reset(): void {
		this.asked.length = 0;
		this.askedFiles.length = 0;
		this.pageSize = 100;
		this.#histories.clear();
		this.#traces.clear();
		this.#failures.clear();
		this.#held = null;
		this.#files.clear();
		this.#filesFailures.clear();
		this.#heldFiles = null;
		this.askedFilesAt.length = 0;
		this.#filesAt.clear();
		this.#filesAtFailures.clear();
		this.#heldFilesAt = null;
		this.#hunks.clear();
		this.askedPresses.length = 0;
		this.askedStarts.length = 0;
		this.#presses.clear();
		this.askedCharacterPresses.length = 0;
		this.#characterPresses.clear();
		this.#starts.clear();
	}

	async press(shown: ShownLines): Promise<Pressed> {
		this.askedPresses.push(shown);
		await this.#wait();

		const pressed = this.#presses.get(pressKeyOf(shown));
		if (pressed instanceof Error) throw pressed;
		return pressed ?? { status: "pressed", steps: [], starts: [] };
	}

	async pressCharacters(
		shown: ShownLines,
		drawn: string,
	): Promise<PressedCharacters> {
		this.askedCharacterPresses.push({ shown, drawn });
		await this.#wait();

		const pressed = this.#characterPresses.get(
			characterPressKeyOf(shown, drawn),
		);
		if (pressed instanceof Error) throw pressed;
		if (pressed === undefined)
			throw new Error(`No press seeded for "${drawn}"`);
		return pressed;
	}

	async fileStarts(shown: ShownFile): Promise<readonly FileAtCommit[]> {
		this.askedStarts.push(shown);
		await this.#wait();

		const starts = this.#starts.get(startsKeyOf(shown));
		if (starts instanceof Error) throw starts;
		return starts ?? [];
	}

	async #wait(): Promise<void> {
		const held = this.#held;
		if (held !== null) await new Promise<void>((answer) => held.push(answer));
	}

	async pageOf(file: HistoryScope, skip: number): Promise<FileHistoryPage> {
		this.asked.push({ file, skip });
		const held = this.#held;
		if (held !== null) await new Promise<void>((answer) => held.push(answer));

		const failure = this.#failures.get(keyOf(file));
		if (failure !== undefined) throw new Error(failure);

		const changes = this.#histories.get(keyOf(file)) ?? [];
		return {
			changes: changes.slice(skip, skip + this.pageSize),
			more: skip + this.pageSize < changes.length,
			trace: this.#traces.get(keyOf(file)),
		};
	}

	async filesOf(commit: string): Promise<readonly FileDiff[]> {
		this.askedFiles.push(commit);
		const held = this.#heldFiles;
		if (held !== null) await new Promise<void>((answer) => held.push(answer));

		const failure = this.#filesFailures.get(commit);
		if (failure !== undefined) throw new Error(failure);

		return this.#files.get(commit) ?? [];
	}

	async filesAt(commit: string): Promise<readonly RevisionFile[]> {
		this.askedFilesAt.push(commit);
		const held = this.#heldFilesAt;
		if (held !== null) await new Promise<void>((answer) => held.push(answer));

		const failure = this.#filesAtFailures.get(commit);
		if (failure !== undefined) throw new Error(failure);

		return this.#filesAt.get(commit) ?? [];
	}

	async hunksBetween(
		base: string,
		file: FileAtCommit,
	): Promise<readonly DiffHunk[]> {
		return this.#hunks.get(hunksKeyOf(base, file)) ?? [];
	}
}

function keyOf(file: HistoryScope): string {
	const { pressed } = file;
	return JSON.stringify([
		file.commit,
		file.path,
		file.lines,
		pressed && [
			pressed.line,
			pressed.text,
			pressed.from,
			pressed.to,
			pressed.trail,
		],
		file.chosen ?? [],
	]);
}

function pressKeyOf(shown: ShownLines): string {
	return JSON.stringify([
		startsKeyOf(shown),
		shown.lines.first,
		shown.lines.last,
		shown.shownId,
		shown.ignoreWhitespace,
	]);
}

function characterPressKeyOf(shown: ShownLines, drawn: string): string {
	return JSON.stringify([pressKeyOf(shown), drawn]);
}

function startsKeyOf(shown: ShownFile): string {
	const oid = shown.side.type === "commit" ? shown.side.oid : null;
	return JSON.stringify([shown.side.type, oid, shown.path]);
}

function hunksKeyOf(base: string, file: FileAtCommit): string {
	return JSON.stringify([base, file.commit, file.path]);
}

/** A change to `src/retry.ts` in `commit`, with every field filled in, so a test
 *  names only what it reads. */
export function aFileChange(
	commit: string,
	overrides: Partial<FileChange> = {},
): FileChange {
	return {
		commit,
		summary: `Change ${commit.slice(0, 7)}`,
		authorName: "Ana Lima",
		authorTime: 1_765_000_000,
		path: "src/retry.ts",
		change: { kind: "edited" },
		lines: null,
		...overrides,
	};
}

/** A file a commit changed, as a commit's file list holds it, with no content
 *  read, so a test names only its path and what the commit did to it. */
export function aChangedFile(
	path: string,
	status: DiffStatus = "Modified",
): FileDiff {
	return {
		path,
		old_path: null,
		status,
		is_binary: false,
		old_size: null,
		new_size: null,
		old_id: null,
		new_id: null,
		hunks: [],
	};
}
