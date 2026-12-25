import type { ContentMode } from "../files/diff-modes.js";
import { isChange } from "./diff-line.js";
import type { DiffRow, DiffRowModel } from "./diff-rows.js";

/**
 * The rows `]` and `[` step between, in order: each hunk's first row when the
 * rows show hunks, and the first row of each run of changed lines when they
 * show the file whole. A file shown whole arrives as one hunk, so stepping
 * between hunks there would have nowhere to go.
 */
export function stepRows(model: DiffRowModel, content: ContentMode): number[] {
	if (content === "hunk") return model.hunkNav.map((entry) => entry.rowIndex);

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

/** Where the run of changed lines starting at `start` ends, exclusive. */
export function changeRunEnd(model: DiffRowModel, start: number): number {
	for (let index = start; index < model.rows.length; index++) {
		const row = model.rows[index];
		if (!isChangeRow(row) && !isThreadRow(row)) return index;
	}

	return model.rows.length;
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
