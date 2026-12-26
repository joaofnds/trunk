import type { DiffSides } from "../../../lib/files/diff-sides.js";
import type { BlameColumn } from "../../../lib/history/blame-column.svelte.js";
import type { LineAuthor } from "../../../lib/history/line-author.js";
import { blameColumnOver } from "../blame-column-over.js";
import type { FakeLineAuthors } from "../fake-line-authors.js";
import { noAuthors } from "./plain-layout.js";
import { modifiedFile, showFullFile } from "./shown-full-file.js";

interface ShownBlame {
	readonly blame: BlameColumn;
	/** The changes the reader asked to see from it. */
	readonly opened: readonly LineAuthor[];
}

/** The whole-file view of `modifiedFile` with its blame column open. */
export async function showBlame(
	authors: FakeLineAuthors,
	sides: DiffSides,
): Promise<ShownBlame> {
	const blame = blameColumnOver(authors, sides);
	const opened: LineAuthor[] = [];
	await blame.open(modifiedFile);
	showFullFile({
		authors: { ...noAuthors, blame, open: (author) => opened.push(author) },
	});

	return { blame, opened };
}
