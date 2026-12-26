import type { DiffLine } from "../../../lib/command-replies.js";
import type { DiffSides } from "../../../lib/files/diff-sides.js";
import { unchanged } from "../changed-file.js";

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

export function wholeFileLine(line: number): DiffLine {
	return unchanged("retry(2500)", line);
}
