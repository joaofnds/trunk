import type { RevSpec } from "../../lib/command-arguments.js";
import type { OriginRefusal } from "../../lib/command-replies.js";
import { pathKey } from "../../lib/files/file-status.js";
import type { ShownLines } from "../../lib/files/shown-file.js";
import type { FileAtCommit } from "../../lib/history/file-history.js";
import {
	type Credits,
	IgnoreListRefused,
	type LastChange,
	type LineAuthor,
	type LineAuthors,
} from "../../lib/history/line-author.js";

export class FakeLineAuthors implements LineAuthors {
	readonly asked: ShownLines[] = [];
	readonly #authors = new Map<number, LastChange>();
	readonly #authorsAt = new Map<string, LastChange>();
	readonly #refusals = new Map<string, OriginRefusal>();
	readonly #failures = new Map<number, Error>();
	#held: (() => void)[] | null = null;

	seed(line: number, change: LastChange): void {
		this.#authors.set(line, change);
	}

	/** Credits the lines of one side from `first` on, one change to a line. */
	seedLines(
		side: RevSpec,
		first: number,
		changes: readonly LastChange[],
	): void {
		for (const [offset, change] of changes.entries()) {
			this.#authorsAt.set(keyAt(side, first + offset), change);
		}
	}

	refuse(side: RevSpec, reason: OriginRefusal): void {
		this.#refusals.set(JSON.stringify(side), reason);
	}

	failOn(line: number, message: string): void {
		this.#failures.set(line, new Error(message));
	}

	refuseListOn(line: number, message: string): void {
		this.#failures.set(line, new IgnoreListRefused(message));
	}

	hold(): void {
		this.#held ??= [];
	}

	release(): void {
		const held = this.#held ?? [];
		this.#held = null;
		for (const answer of held) answer();
	}

	async creditsOf(shown: ShownLines): Promise<Credits> {
		this.asked.push(shown);
		const held = this.#held;
		if (held !== null) await new Promise<void>((answer) => held.push(answer));

		const reason = this.#refusals.get(JSON.stringify(shown.side));
		if (reason !== undefined) return { status: "refused", reason };

		const { first, last } = shown.lines;
		const lines = Array.from(
			{ length: last - first + 1 },
			(_, offset) => first + offset,
		);
		const changes = lines.map((line) => this.#changeAt(shown.side, line));
		return { status: "credited", changes };
	}

	#changeAt(side: RevSpec, line: number): LastChange {
		const failure = this.#failures.get(line);
		if (failure !== undefined) throw failure;

		return (
			this.#authorsAt.get(keyAt(side, line)) ??
			this.#authors.get(line) ??
			aLineAuthor(`Line ${line}`)
		);
	}
}

function keyAt(side: RevSpec, line: number): string {
	return JSON.stringify([side, line]);
}

export function aLineAuthor(
	name: string,
	before: FileAtCommit | null = null,
): LineAuthor {
	return {
		commit: "5eed000000000000000000000000000000000000",
		summary: "Back off before retrying",
		name,
		time: 1_765_000_000,
		sourcePath: pathKey("src/backoff.ts"),
		sourceLine: 12,
		credit: "changed",
		boundary: false,
		before,
	};
}
