import type { BlameTarget } from "../../lib/blame-target.js";
import type { FileAtCommit } from "../../lib/file-history.js";
import type { LineAuthor, LineAuthors } from "../../lib/line-author.js";

/** Authors it was seeded with by line number, answered at once, and every line
 *  it was asked about. */
export class FakeLineAuthors implements LineAuthors {
	readonly asked: BlameTarget[] = [];
	readonly #authors = new Map<number, LineAuthor>();
	readonly #failures = new Map<number, string>();

	seed(line: number, author: LineAuthor): void {
		this.#authors.set(line, author);
	}

	failOn(line: number, message: string): void {
		this.#failures.set(line, message);
	}

	async authorOf(target: BlameTarget): Promise<LineAuthor> {
		this.asked.push(target);
		const failure = this.#failures.get(target.line);
		if (failure !== undefined) throw new Error(failure);

		const author = this.#authors.get(target.line);
		if (author === undefined) throw new Error(`no author for ${target.line}`);

		return author;
	}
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
