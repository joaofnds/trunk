import type { ContentMode } from "../files/diff-modes.js";
import { isChange } from "./diff-line.js";
import type { DiffRow, DiffRowModel } from "./diff-rows.js";

/** A file shown whole arrives as one hunk, so stepping between hunks there
 *  would have nowhere to go, and each run of changed lines is a stop
 *  instead. */
export function stepRows(model: DiffRowModel, content: ContentMode): number[] {
	if (content === "hunk") return Array.from(model.hunkStarts);

	const starts: number[] = [];
	let priorChange = false;
	for (const [index, row] of model.rows.entries()) {
		if (isThreadRow(row)) continue;

		const changed = isChangeRow(row);
		if (changed && !priorChange) starts.push(index);

		priorChange = changed;
	}

	return starts;
}

/** The end is exclusive. */
export function changeRunEnd(model: DiffRowModel, start: number): number {
	const end = model.rows.findIndex(
		(row, index) => index >= start && !isChangeRow(row) && !isThreadRow(row),
	);
	return end === -1 ? model.rows.length : end;
}

function isChangeRow(row: DiffRow): boolean {
	if (row.kind === "line") return isChange(row.line);

	if (row.kind !== "pair") return false;

	const { left, right } = row.row;

	return (
		(left !== null && isChange(left.line)) ||
		(right !== null && isChange(right.line))
	);
}

function isThreadRow(row: DiffRow): boolean {
	return row.kind === "comment";
}
