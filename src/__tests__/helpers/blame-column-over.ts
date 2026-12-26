import type { DiffSides } from "../../lib/files/diff-sides.js";
import { BlameColumn } from "../../lib/history/blame-column.svelte.js";
import type { FakeLineAuthors } from "./fake-line-authors.js";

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
