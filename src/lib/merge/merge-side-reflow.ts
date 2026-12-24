import { windowFor } from "../virtual-window.js";
import type { MergeSide, MergeSideRow, SideRows } from "./merge-side-rows.js";

interface Reflow {
	readonly before: SideRows;
	readonly after: SideRows;
	readonly top: number;
	readonly viewport: number;
	/** The conflict that stays where it is on screen, when it is on screen. */
	readonly focusedRegion?: number | undefined;
	/** The side whose line stays at the top otherwise. */
	readonly readingSide: MergeSide;
}

/** Where the sides scroll to once their rows are laid out anew, so what the
 *  reader looks at stays in place. */
export function reflowedSideTop(reflow: Reflow): number {
	const { before, after, top } = reflow;
	const focused = focusedConflictTop(reflow);
	if (focused !== undefined) return focused;

	const first = windowFor(before.offsets, {
		scrollTop: top,
		viewportHeight: 0,
		overscanPx: 0,
	}).start;
	const anchor = before.rows[first];
	if (!anchor) return 0;

	const row = rowShowing(anchor, after, reflow.readingSide);
	if (row === undefined) return top;

	const within = Math.min(
		top - before.offsets[first],
		after.rows[row].height - 1,
	);
	return after.offsets[row] + within;
}

function focusedConflictTop(reflow: Reflow): number | undefined {
	const { before, after, top, viewport, focusedRegion } = reflow;
	if (focusedRegion === undefined) return undefined;

	const header = before.regionTops[focusedRegion];
	const onScreen = header >= top && header < top + viewport;
	if (!onScreen) return undefined;

	return Math.max(0, after.regionTops[focusedRegion] - (header - top));
}

/** The row that shows what a row of an earlier layout showed: its line, the gap
 *  the line folded into, or the row in the same place. */
function rowShowing(
	anchor: MergeSideRow,
	{ rows, gaps }: SideRows,
	readingSide: MergeSide,
): number | undefined {
	const other = readingSide === "ours" ? "theirs" : "ours";
	const side = anchor[readingSide] ? readingSide : other;
	const key = anchor[side]?.key;
	if (key !== undefined) {
		const line = found(rows.findIndex((row) => row[side]?.key === key));
		const shown = line ?? gaps.get(anchor.regionIdx)?.row;
		if (shown !== undefined) return shown;
	}

	return found(
		rows.findIndex(
			(row) => row.regionIdx === anchor.regionIdx && row.slot === anchor.slot,
		),
	);
}

function found(index: number): number | undefined {
	return index < 0 ? undefined : index;
}
