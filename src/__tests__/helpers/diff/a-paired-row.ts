import type { DiffLine } from "../../../lib/command-replies.js";
import type { DiffRow } from "../../../lib/diff/diff-rows.js";

export const aPairedRow = (
	left: DiffLine | null,
	right: DiffLine | null,
): DiffRow => ({
	kind: "pair",
	hunkIndex: 0,
	row: {
		left: left && { line: left, lineIndex: 0 },
		right: right && { line: right, lineIndex: 0 },
	},
	leftColumns: 0,
	rightColumns: 0,
	markerLeft: null,
	markerRight: null,
	leftEndingNote: null,
	rightEndingNote: null,
});
