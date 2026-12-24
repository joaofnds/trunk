import { inlineSide } from "../files/shown-file.js";
import type { ShownLine } from "../history/blame-column.svelte.js";
import type { DiffRow } from "./diff-rows.js";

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

export interface SplitShownLines {
	readonly unchanged: (ShownLine | null)[];
	readonly old: (ShownLine | null)[];
	readonly new: (ShownLine | null)[];
}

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
