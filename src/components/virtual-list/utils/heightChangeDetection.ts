/**
 * Checks if a height change is significant enough to warrant marking an item as dirty.
 *
 * This function compares the new measured height against the cached height for an item
 * and determines if the difference exceeds the specified margin of error. Items with
 * no previous measurement are always considered significant.
 *
 * @param itemIndex - The index of the item in the virtual list.
 * @param newHeight - The new measured height in pixels.
 * @param heightCache - Cache of previously measured item heights.
 * @param marginOfError - Height difference threshold in pixels. Changes
 *     smaller than this value are considered insignificant.
 * @returns Returns true if the height change exceeds the margin of error
 *     or if this is the first measurement for the item.
 */
export const isSignificantHeightChange = (
	itemIndex: number,
	newHeight: number,
	heightCache: Record<number, number>,
	marginOfError = 1,
): boolean => {
	const previousHeight = heightCache[itemIndex];
	if (previousHeight === undefined) {
		// First time seeing this item, mark as significant
		return true;
	}
	const heightDifference = Math.abs(newHeight - previousHeight);
	return heightDifference > marginOfError;
};
