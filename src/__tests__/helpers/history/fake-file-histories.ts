import type { DiffHunk, FileStatus } from "../../../lib/command-replies.js";
import { pathKey } from "../../../lib/files/file-status.js";
import type { ShownFile, ShownLines } from "../../../lib/files/shown-file.js";
import type {
	FileAtCommit,
	FileChange,
	FileHistories,
	FileHistoryPage,
	FileStart,
	HistoryScope,
	Pressed,
} from "../../../lib/history/file-history.js";

interface Asked {
	readonly file: HistoryScope;
	readonly skip: number;
}

export class FakeFileHistories implements FileHistories {
	readonly asked: Asked[] = [];
	readonly askedFiles: string[] = [];
	pageSize = 100;
	readonly #histories = new Map<string, readonly FileChange[]>();
	readonly #failures = new Map<string, string>();
	#held: (() => void)[] | null = null;
	readonly #files = new Map<string, readonly FileStatus[]>();
	readonly #filesFailures = new Map<string, string>();
	#heldFiles: (() => void)[] | null = null;
	readonly #hunks = new Map<string, readonly DiffHunk[]>();
	readonly askedPresses: ShownLines[] = [];
	readonly askedStarts: ShownFile[] = [];
	readonly #presses = new Map<string, Pressed | Error>();
	readonly #starts = new Map<string, readonly FileStart[] | Error>();

	seedPress(shown: ShownLines, pressed: Pressed): void {
		this.#presses.set(pressKeyOf(shown), pressed);
	}

	failPress(shown: ShownLines, failure: string | Error): void {
		this.#presses.set(
			pressKeyOf(shown),
			typeof failure === "string" ? new Error(failure) : failure,
		);
	}

	seedStarts(shown: ShownFile, starts: readonly FileStart[]): void {
		this.#starts.set(startsKeyOf(shown), starts);
	}

	failStarts(shown: ShownFile, message: string): void {
		this.#starts.set(startsKeyOf(shown), new Error(message));
	}

	seed(file: HistoryScope, changes: readonly FileChange[]): void {
		this.#histories.set(keyOf(file), changes);
	}

	failOn(file: HistoryScope, message: string): void {
		this.#failures.set(keyOf(file), message);
	}

	hold(): void {
		this.#held ??= [];
	}

	release(): void {
		const held = this.#held ?? [];
		this.#held = null;
		for (const answer of held) answer();
	}

	releaseLatest(): void {
		this.#held?.pop()?.();
	}

	releaseLatestFirst(): void {
		const held = this.#held ?? [];
		this.#held = null;
		for (const answer of held.reverse()) answer();
	}

	seedFiles(commit: string, files: readonly FileStatus[]): void {
		this.#files.set(commit, files);
	}

	failFilesOf(commit: string, message: string): void {
		this.#filesFailures.set(commit, message);
	}

	holdFiles(): void {
		this.#heldFiles ??= [];
	}

	releaseFilesLatestFirst(): void {
		const held = this.#heldFiles ?? [];
		this.#heldFiles = null;
		for (const answer of held.reverse()) answer();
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
		this.#failures.clear();
		this.#held = null;
		this.#files.clear();
		this.#filesFailures.clear();
		this.#heldFiles = null;
		this.#hunks.clear();
		this.askedPresses.length = 0;
		this.askedStarts.length = 0;
		this.#presses.clear();
		this.#starts.clear();
	}

	async press(shown: ShownLines): Promise<Pressed> {
		this.askedPresses.push(shown);
		await this.#wait();

		const pressed = this.#presses.get(pressKeyOf(shown));
		if (pressed instanceof Error) throw pressed;

		return pressed ?? { status: "pressed", steps: [], starts: [] };
	}

	async fileStarts(shown: ShownFile): Promise<readonly FileStart[]> {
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
		};
	}

	async filesOf(commit: string): Promise<readonly FileStatus[]> {
		this.askedFiles.push(commit);
		const held = this.#heldFiles;
		if (held !== null) await new Promise<void>((answer) => held.push(answer));

		const failure = this.#filesFailures.get(commit);
		if (failure !== undefined) throw new Error(failure);

		return this.#files.get(commit) ?? [];
	}

	async hunksBetween(
		base: string,
		file: FileAtCommit,
	): Promise<readonly DiffHunk[]> {
		return this.#hunks.get(hunksKeyOf(base, file)) ?? [];
	}
}

function keyOf(file: HistoryScope): string {
	return JSON.stringify([file.commit, file.path, file.lines]);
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

function startsKeyOf(shown: ShownFile): string {
	const oid = shown.side.type === "commit" ? shown.side.oid : null;
	return JSON.stringify([shown.side.type, oid, shown.path]);
}

function hunksKeyOf(base: string, file: FileAtCommit): string {
	return JSON.stringify([base, file.commit, file.path]);
}

export function aFileChange(
	commit: string,
	overrides: Partial<FileChange> = {},
): FileChange {
	return {
		commit,
		summary: `Change ${commit.slice(0, 7)}`,
		authorName: "Ana Lima",
		authorTime: 1_765_000_000,
		path: pathKey("src/retry.ts"),
		change: { kind: "edited" },
		lines: null,
		...overrides,
	};
}
