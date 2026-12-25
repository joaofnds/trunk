import type { DiffRow, MarkdownDiff } from "../command-replies.js";
import type { ContentMode } from "../files/diff-modes.js";

/** A row of the rendered document as every layout draws it, or the unchanged
 *  lines folded away between two of them. */
export type RenderedRow =
	| {
			readonly kind: "row";
			readonly row: DiffRow;
			/** Which change this is, counted down the document. */
			readonly change: number | null;
	  }
	| { readonly kind: "hidden"; readonly lines: number };

/** Lines of a file, both ends included. */
export interface LineSpan {
	readonly start: number;
	readonly end: number;
}

export function hasChanges(rows: readonly DiffRow[]): boolean {
	return rows.some((row) => row.kind !== "unchanged");
}

/** The side a whole file is missing from: before it was added, or after it was
 *  deleted. */
export function absentSide(
	rows: readonly DiffRow[],
): "before" | "after" | null {
	if (rows.length === 0) return null;
	if (rows.every((row) => row.kind === "added")) return "before";
	if (rows.every((row) => row.kind === "removed")) return "after";

	return null;
}

/** The rows to draw. A document without a change is drawn whole in hunk mode
 *  too, since folding it would leave nothing. */
export function renderedRows(
	{ rows, changedLines }: MarkdownDiff,
	{
		contentMode,
		contextLines,
	}: { contentMode: ContentMode; contextLines: number },
): RenderedRow[] {
	const kept =
		contentMode === "hunk" && hasChanges(rows)
			? rowsInContext(rows, changedLines, contextLines)
			: rows.map(() => true);

	const drawn: RenderedRow[] = [];
	let change = 0;
	let lastLine: number | null = null;
	let folding = false;
	for (const [at, row] of rows.entries()) {
		if (!kept[at]) {
			folding = true;
			continue;
		}

		const { start, end } = afterLines(row);
		if (folding && lastLine !== null) {
			drawn.push({ kind: "hidden", lines: start - lastLine - 1 });
		}
		drawn.push({
			kind: "row",
			row,
			change: row.kind === "unchanged" ? null : change++,
		});
		lastLine = end;
		folding = false;
	}

	return drawn;
}

/** Whether each row is a change or near one, as a source hunk's context is:
 *  within `contextLines` of a line that changed, never of a changed row's whole
 *  span, which would pull in every block beside a long edited one. */
function rowsInContext(
	rows: readonly DiffRow[],
	changedLines: readonly number[],
	contextLines: number,
): boolean[] {
	// A pure deletion marks no line of the new file, so the place it left gives
	// it context on both sides.
	const deletions = rows.flatMap((row) =>
		row.kind === "removed" ? [row.afterAnchor] : [],
	);
	const changes = [...changedLines, ...deletions];

	const kept = rows.map((row) => {
		if (row.kind !== "unchanged") return true;

		const { start, end } = afterLines(row);
		return changes.some(
			(line) => line >= start - contextLines && line <= end + contextLines,
		);
	});

	return withHeadings(rows, kept);
}

/** Keeps the heading over any kept row, so a long edited section still says
 *  which one it is (João, 2026-09-07). */
function withHeadings(
	rows: readonly DiffRow[],
	kept: readonly boolean[],
): boolean[] {
	const shown = Array.from(kept);
	let sectionKept = false;
	for (let at = rows.length - 1; at >= 0; at--) {
		const row = rows[at];
		if (row.kind === "unchanged" && row.blockKind === "heading") {
			shown[at] ||= sectionKept;
			sectionKept = false;
		} else if (shown[at]) {
			sectionKept = true;
		}
	}

	return shown;
}

/** The lines a row holds in the new file. A removed one holds none, so it
 *  stands at the line it was removed after. */
function afterLines(row: DiffRow): LineSpan {
	return row.kind === "removed"
		? { start: row.afterAnchor, end: row.afterAnchor }
		: { start: row.afterStart, end: row.afterEnd };
}
