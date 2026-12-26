import type { DiffLine } from "../../../lib/command-replies.js";
import type { DiffSides } from "../../../lib/files/diff-sides.js";
import { BlameColumn } from "../../../lib/history/blame-column.svelte.js";
import { unchanged } from "../changed-file.js";
import type { FakeLineAuthors } from "../fake-line-authors.js";

export function askedSpan(
	side: DiffSides["after"],
	first: number,
	last: number,
) {
	return {
		side,
		path: "src/backoff.ts",
		lines: { first, last },
		shownId: null,
		ignoreWhitespace: false,
	};
}

export function blameColumnOver(
	authors: FakeLineAuthors,
	sides: DiffSides,
	{ ignoreWhitespace = false } = {},
): BlameColumn {
	return new BlameColumn({
		authors,
		sides: () => sides,
		ignoreWhitespace: () => ignoreWhitespace,
	});
}

export function wholeFileLine(line: number): DiffLine {
	return unchanged("retry(2500)", line);
}
