import type { FileAtCommit } from "../../lib/file-history.js";
import {
	type CreditSpan,
	type Credits,
	IgnoreListRefused,
	type LastChange,
	type LineAuthor,
	type LineAuthors,
	type Refusal,
} from "../../lib/line-author.js";
import type { RevSpec } from "../../lib/rev-spec.js";

/** Changes it was seeded with, by line number alone or by side and line, the
 *  sides it refuses, and every span it was asked about. Held reads wait until
 *  the test lets them go, and the rest are answered at once. */
export class FakeLineAuthors implements LineAuthors {
	readonly asked: CreditSpan[] = [];
	readonly #authors = new Map<number, LastChange>();
	readonly #authorsAt = new Map<string, LastChange>();
	readonly #refusals = new Map<string, Refusal>();
	readonly #failures = new Map<number, Error>();
	#held: (() => void)[] | null = null;

	/** Seeds the last change to `line` on any side. */
	seed(line: number, change: LastChange): void {
		this.#authors.set(line, change);
	}

	/** Seeds the last change to `line` of the file as `side` shows it, which
	 *  wins over a change seeded for the line alone. */
	seedAt(side: RevSpec, line: number, change: LastChange): void {
		this.#authorsAt.set(keyAt(side, line), change);
	}

	/** Refuses every line of the file as `side` shows it, for `reason`. */
	refuse(side: RevSpec, reason: Refusal): void {
		this.#refusals.set(JSON.stringify(side), reason);
	}

	failOn(line: number, message: string): void {
		this.#failures.set(line, new Error(message));
	}

	/** Fails every read of `line` as git does when it refuses an ignore list. */
	refuseListOn(line: number, message: string): void {
		this.#failures.set(line, new IgnoreListRefused(message));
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

	async creditsOf(span: CreditSpan): Promise<Credits> {
		this.asked.push(span);
		const held = this.#held;
		if (held !== null) await new Promise<void>((answer) => held.push(answer));

		const reason = this.#refusals.get(JSON.stringify(span.side));
		if (reason !== undefined) return { status: "refused", reason };

		const lines = Array.from(
			{ length: span.last - span.first + 1 },
			(_, offset) => span.first + offset,
		);
		const changes = lines.map((line) => this.#changeAt(span.side, line));
		return { status: "credited", changes };
	}

	#changeAt(side: RevSpec, line: number): LastChange {
		const failure = this.#failures.get(line);
		if (failure !== undefined) throw failure;

		const change =
			this.#authorsAt.get(keyAt(side, line)) ?? this.#authors.get(line);
		if (change === undefined)
			throw new Error(`no author for ${keyAt(side, line)}`);

		return change;
	}
}

function keyAt(side: RevSpec, line: number): string {
	return JSON.stringify([side, line]);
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
