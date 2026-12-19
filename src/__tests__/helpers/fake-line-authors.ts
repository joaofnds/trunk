import type { BlameSpan, BlameTarget } from "../../lib/blame-target.js";
import type { FileAtCommit } from "../../lib/file-history.js";
import {
	IgnoreListRefused,
	type LastChange,
	type LineAuthor,
	type LineAuthors,
} from "../../lib/line-author.js";
import type { RevSpec } from "../../lib/rev-spec.js";

/** Changes it was seeded with, by line number alone or by version and line,
 *  and every line and span it was asked about. Held reads of a span wait until
 *  the test lets them go, and the rest are answered at once. */
export class FakeLineAuthors implements LineAuthors {
	readonly asked: BlameTarget[] = [];
	readonly askedSpans: BlameSpan[] = [];
	readonly #authors = new Map<number, LastChange>();
	readonly #authorsAt = new Map<string, LastChange>();
	readonly #failures = new Map<number, Error>();
	#held: (() => void)[] | null = null;

	seed(line: number, change: LastChange): void {
		this.#authors.set(line, change);
	}

	/** Seeds the last change to `line` in the file as `rev` holds it, which only
	 *  a read of a span answers. */
	seedAt(rev: RevSpec, line: number, change: LastChange): void {
		this.#authorsAt.set(keyAt(rev, line), change);
	}

	failOn(line: number, message: string): void {
		this.#failures.set(line, new Error(message));
	}

	/** Fails every read of `line` as git does when it refuses an ignore list. */
	refuseListOn(line: number, message: string): void {
		this.#failures.set(line, new IgnoreListRefused(message));
	}

	/** Makes every read of a span from now on wait for `release`. */
	hold(): void {
		this.#held ??= [];
	}

	/** Answers the held reads in the order they were asked. */
	release(): void {
		const held = this.#held ?? [];
		this.#held = null;
		for (const answer of held) answer();
	}

	async authorOf(target: BlameTarget): Promise<LastChange> {
		this.asked.push(target);
		const failure = this.#failures.get(target.line);
		if (failure !== undefined) throw failure;

		const author = this.#authors.get(target.line);
		if (author === undefined) throw new Error(`no author for ${target.line}`);

		return author;
	}

	async authorsOf(span: BlameSpan): Promise<readonly LastChange[]> {
		this.askedSpans.push(span);
		const held = this.#held;
		if (held !== null) await new Promise<void>((answer) => held.push(answer));

		const lines = Array.from(
			{ length: span.last - span.first + 1 },
			(_, offset) => span.first + offset,
		);

		return lines.map((line) => this.#authorAt(span.rev, line));
	}

	#authorAt(rev: RevSpec, line: number): LastChange {
		const failure = this.#failures.get(line);
		if (failure !== undefined) throw failure;

		const author = this.#authorsAt.get(keyAt(rev, line));
		if (author === undefined)
			throw new Error(`no author for ${keyAt(rev, line)}`);

		return author;
	}
}

function keyAt(rev: RevSpec, line: number): string {
	return JSON.stringify([rev, line]);
}

/** A line's author with every field filled in, so a test names only who and,
 *  where it matters, the file before the change. */
export function aLineAuthor(
	name: string,
	before: FileAtCommit | null = null,
): LineAuthor {
	return {
		commit: "5eed000000000000000000000000000000000000",
		summary: "Back off before retrying",
		name,
		time: 1_765_000_000,
		sourcePath: "src/backoff.ts",
		sourceLine: 12,
		credit: "changed",
		boundary: false,
		before,
	};
}
