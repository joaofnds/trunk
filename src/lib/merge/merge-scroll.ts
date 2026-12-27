import { itemAt } from "../item-at.js";
import { partitionPoint } from "../partition-point.js";

/**
 * The top of each region in one pane plus the bottom of the last, so region `r` spans
 * `[tops[r], tops[r + 1])`. The output holds only the lines the selection keeps, so the
 * same pixel offset points at different lines in it and in the sides.
 */
type RegionLayout = ArrayLike<number>;

export function mapOffset(
	from: RegionLayout,
	to: RegionLayout,
	y: number,
): number {
	const last = from.length - 1;
	if (last <= 0) return y;

	const end = itemAt(from, last);
	if (y >= end) return itemAt(to, last) + (y - end);

	if (y < 0) return 0;

	const region = regionAt(from, y);
	const top = itemAt(from, region);
	const height = itemAt(from, region + 1) - top;
	const fraction = height === 0 ? 0 : (y - top) / height;

	const mappedTop = itemAt(to, region);
	const mappedHeight = itemAt(to, region + 1) - mappedTop;
	return mappedTop + fraction * mappedHeight;
}

/** Index of the region containing y, or the final boundary beyond the document. */
export function regionAt(from: RegionLayout, y: number): number {
	const reached = partitionPoint(from, (top) => top <= y);

	return Math.max(0, reached - 1);
}

export function conflictNearest(
	headerCentres: readonly number[],
	middle: number,
): number {
	let nearest = 0;
	let least = Number.POSITIVE_INFINITY;
	for (const [conflict, centre] of headerCentres.entries()) {
		const distance = Math.abs(centre - middle);
		if (distance < least) {
			nearest = conflict;
			least = distance;
		}
	}

	return nearest;
}
