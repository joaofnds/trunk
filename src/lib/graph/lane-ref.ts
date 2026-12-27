import type { RefLabel } from "../command-replies.js";
import { type GraphRow, WipRow } from "./wip-row.js";

/**
 * The ref on the commit that opened the lane, never the nearest ref above the row: a column
 * freed by one branch and taken by another, and a tag inside a branch's lane, are both
 * nearer without naming the row's line of history.
 */
export function laneRefForRow(
	rows: readonly GraphRow[],
	index: number,
): RefLabel | undefined {
	const row = rows[index];
	if (row === undefined || row instanceof WipRow) return undefined;

	return row.lane_ref ?? undefined;
}
