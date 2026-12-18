import type {
	FileAtCommit,
	FileChange,
	FileHistories,
	FileHistoryPage,
} from "../../lib/file-history.js";

interface Asked {
	readonly file: FileAtCommit;
	readonly skip: number;
}

/** Histories it was seeded with, served `pageSize` changes at a time, and every
 *  page it was asked for. Held reads wait until the test lets them go. */
export class FakeFileHistories implements FileHistories {
	readonly asked: Asked[] = [];
	pageSize = 100;
	readonly #histories = new Map<string, readonly FileChange[]>();
	readonly #failures = new Map<string, string>();
	#held: (() => void)[] | null = null;

	seed(file: FileAtCommit, changes: readonly FileChange[]): void {
		this.#histories.set(keyOf(file), changes);
	}

	failOn(file: FileAtCommit, message: string): void {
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

	reset(): void {
		this.asked.length = 0;
		this.pageSize = 100;
		this.#histories.clear();
		this.#failures.clear();
		this.#held = null;
	}

	async pageOf(file: FileAtCommit, skip: number): Promise<FileHistoryPage> {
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
}

function keyOf(file: FileAtCommit): string {
	return JSON.stringify([file.commit, file.path]);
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
		authorEmail: "ana@example.com",
		authorTime: 1_765_000_000,
		path: "src/retry.ts",
		change: { kind: "edited" },
		...overrides,
	};
}
