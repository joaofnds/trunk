import { pathKey } from "../../../lib/files/file-status.js";
import type { ShownLines } from "../../../lib/files/shown-file.js";
import { RememberedLineAuthors } from "../../../lib/history/remembered-line-authors.js";
import type { FakeLineAuthors } from "../fake-line-authors.js";

export const LINES: ShownLines = {
	side: { type: "commit", oid: "c0ffee0000000000000000000000000000000000" },
	path: pathKey("src/backoff.ts"),
	lines: { first: 12, last: 12 },
	shownId: null,
	ignoreWhitespace: false,
};

export function linesIn(path: string): ShownLines {
	return { ...LINES, path: pathKey(path) };
}

export function rememberedAuthors(
	git: FakeLineAuthors,
	capacity = 10,
): RememberedLineAuthors {
	return new RememberedLineAuthors(git, capacity);
}

export function pathsAsked(git: FakeLineAuthors): string[] {
	return git.asked.map((span) => span.path);
}
