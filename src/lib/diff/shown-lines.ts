import { inlineSide } from "../files/shown-file.js";
import type { ShownLine } from "../history/blame-column.svelte.js";
import type { DiffRow } from "./diff-rows.js";

/** The line of the file at `path` each row of the unified layout shows, read
 *  from the side its change leaves it on, or null where a row shows none. */
export function inlineShownLines(
	rows: readonly DiffRow[],
	path: string,
): (ShownLine | null)[] {
	return rows.map((row) =>
		row.kind === "line" && row.path === path
			? { line: row.line, side: inlineSide(row.line) }
			: null,
	);
}

/** The lines of a file each row of the split layout shows, as the column between
 *  the halves credits them: an unchanged line once, since both halves show the
 *  same text, and a changed row's halves each on its own side. */
export interface SplitShownLines {
	readonly unchanged: (ShownLine | null)[];
	readonly old: (ShownLine | null)[];
	readonly new: (ShownLine | null)[];
}

/** The lines of the file at `path` each row of the split layout shows. */
export function splitShownLines(
	rows: readonly DiffRow[],
	path: string,
): SplitShownLines {
	const shown: SplitShownLines = { unchanged: [], old: [], new: [] };
	for (const row of rows) {
		const pair = row.kind === "pair" && row.path === path ? row.row : null;
		const before = pair?.left?.line;
		const after = pair?.right?.line;
		const unchanged = after?.origin === "Context";

		shown.unchanged.push(unchanged ? { line: after, side: "new" } : null);
		shown.old.push(before && !unchanged ? { line: before, side: "old" } : null);
		shown.new.push(after && !unchanged ? { line: after, side: "new" } : null);
	}

	return shown;
}
