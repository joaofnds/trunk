export function itemAt<T>(items: ArrayLike<T>, index: number): T {
	const item = items[index];
	if (item === undefined) {
		throw new RangeError(
			`no item at index ${index} of a list of ${items.length}`,
		);
	}

	return item;
}

export function lastItem<T>(items: ArrayLike<T>): T {
	return itemAt(items, items.length - 1);
}
