/** The item at an index the caller already knows is in the list. Throws where
 *  a plain read would hand on `undefined`. */
export function itemAt<T>(items: ArrayLike<T>, index: number): T {
	const item = items[index];
	if (item === undefined) {
		throw new RangeError(
			`no item at index ${index} of a list of ${items.length}`,
		);
	}

	return item;
}

/** The last item of a list the caller already knows is not empty. */
export function lastItem<T>(items: ArrayLike<T>): T {
	return itemAt(items, items.length - 1);
}
