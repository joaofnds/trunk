import { pathKey } from "../../../lib/files/file-status.js";
import type { ShownLines } from "../../../lib/files/shown-file.js";
import type { Credits, LineAuthors } from "../../../lib/history/line-author.js";
import { RememberedLineAuthors } from "../../../lib/history/remembered-line-authors.js";
import type { FakeLineAuthors } from "../fake-line-authors.js";

export const LINES: ShownLines = {
	side: { type: "commit", oid: "c0ffee0000000000000000000000000000000000" },
	path: pathKey("src/backoff.ts"),
	lines: { first: 12, last: 12 },
	shownId: null,
	ignoreWhitespace: false,
};

export async function askInTurn(
	authors: RememberedLineAuthors,
	paths: readonly string[],
): Promise<void> {
	for (const path of paths) {
		await authors.creditsOf({ ...LINES, path: pathKey(path) });
	}
}

/** Answers each read with the next of `replies`, and fails one past the last. */
export function readsInTurn(...replies: Promise<Credits>[]): LineAuthors {
	return {
		creditsOf: () => {
			const reply = replies.shift();
			if (!reply) throw new Error("asked for more reads than were given");

			return reply;
		},
	};
}

export function rememberedAuthors(
	git: LineAuthors,
	capacity = 10,
): RememberedLineAuthors {
	return new RememberedLineAuthors(git, capacity);
}

export function pathsAsked(git: FakeLineAuthors): string[] {
	return git.asked.map((span) => span.path);
}
