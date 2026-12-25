import type { DiffHunk } from "../../lib/command-replies.js";

/** A hunk with no lines, spanning what a header such as `@@ -5,2 +4,0 @@` says,
 *  where a count git leaves out is 1. */
export function hunkOf(header: string): DiffHunk {
	const span = /^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@$/.exec(header);
	if (span === null) throw new Error(`not a hunk header: ${header}`);

	const [, oldStart, oldLines = "1", newStart, newLines = "1"] = span;

	return {
		header,
		old_start: Number(oldStart),
		old_lines: Number(oldLines),
		new_start: Number(newStart),
		new_lines: Number(newLines),
		lines: [],
	};
}
