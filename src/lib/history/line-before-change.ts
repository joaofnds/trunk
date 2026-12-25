import type { DiffHunk } from "../command-replies.js";

/** Where a line of a file stood before a change, from the change's hunks in file
 *  order, read with no context lines, since a context line inside a hunk would read
 *  as written. A line the change wrote maps to the line it replaced at its place, or
 *  to the last replaced line past those, and a line it added in place of none maps
 *  to the line above where it went in. */
export function lineBeforeChange(
	hunks: readonly DiffHunk[],
	line: number,
): number {
	let shift = 0;

	for (const hunk of hunks) {
		const newAfter = after(hunk.new_start, hunk.new_lines);
		if (line >= newAfter) {
			shift = after(hunk.old_start, hunk.old_lines) - newAfter;
			continue;
		}

		if (hunk.new_lines === 0 || line < hunk.new_start) return line + shift;

		return replacedLine(hunk, line);
	}

	return line + shift;
}

/** The first line past a span, where a span of no lines sits after its start. */
function after(start: number, count: number): number {
	return count === 0 ? start + 1 : start + count;
}

function replacedLine(hunk: DiffHunk, line: number): number {
	if (hunk.old_lines === 0) return Math.max(hunk.old_start, 1);

	return hunk.old_start + Math.min(line - hunk.new_start, hunk.old_lines - 1);
}
