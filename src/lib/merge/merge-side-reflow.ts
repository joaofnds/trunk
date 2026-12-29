import { itemAt } from "../item-at.js";
import { windowFor } from "../virtual-window.js";
import type { MergeSideRow, SideRows } from "./merge-side-rows.js";

interface Reflow {
	readonly before: SideRows;
	readonly after: SideRows;
	readonly top: number;
	readonly viewport: number;
	readonly focusedRegion?: number | undefined;
}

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

	const row = rowShowing(anchor, after);
	if (row === undefined) return top;

	const within = Math.min(
		top - itemAt(before.offsets, first),
		itemAt(after.rows, row).height - 1,
	);

	return itemAt(after.offsets, row) + within;
}

function focusedConflictTop(reflow: Reflow): number | undefined {
	const { before, after, top, viewport, focusedRegion } = reflow;
	if (focusedRegion === undefined) return undefined;

	const header = before.regionTops[focusedRegion];
	if (header === undefined || header < top || header >= top + viewport) {
		return undefined;
	}

	const moved = itemAt(after.regionTops, focusedRegion);

	return Math.max(0, moved - (header - top));
}

function rowShowing(
	{ regionIndex, slot }: MergeSideRow,
	{ rows, gaps }: SideRows,
): number | undefined {
	const same = rows.findIndex(
		(row) => row.regionIndex === regionIndex && row.slot === slot,
	);

	return same < 0 ? gaps.get(regionIndex)?.row : same;
}
