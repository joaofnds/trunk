import { itemAt } from "./item-at.js";

/** How many items of a list pass, where every one that passes comes before
 *  every one that does not. */
export function partitionPoint<T>(
	items: ArrayLike<T>,
	passes: (item: T) => boolean,
): number {
	let start = 0;
	let end = items.length;
	while (start < end) {
		const middle = (start + end) >>> 1;
		if (passes(itemAt(items, middle))) start = middle + 1;
		else end = middle;
	}

	return start;
}
