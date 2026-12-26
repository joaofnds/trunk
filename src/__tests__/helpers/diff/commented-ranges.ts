import type { Thread } from "../../../lib/command-replies.js";
import { buildInlineRows } from "../../../lib/diff/build-diff-rows.js";
import { attachRanges, rangeEdgeAt } from "../../../lib/diff/diff-ranges.js";
import type { DiffRowModel } from "../../../lib/diff/diff-rows.js";
import { added, changedFile, hunkWith } from "../changed-file.js";
import { rowOptions } from "../diff-row-fixture.js";

export const FOUR_ADDED = changedFile([
	hunkWith("@@ -0,0 +1,4 @@", [
		added("one", 1),
		added("two", 2),
		added("three", 3),
		added("four", 4),
	]),
]);

export function rangesOver(comments: readonly Thread[]): DiffRowModel {
	return attachRanges(buildInlineRows(FOUR_ADDED, rowOptions({ comments })));
}

export function edgeRows(
	model: DiffRowModel,
	activeThread: string | null,
): number[] {
	return Array.from(model.rows.keys()).filter((index) =>
		rangeEdgeAt(model, index, activeThread),
	);
}
