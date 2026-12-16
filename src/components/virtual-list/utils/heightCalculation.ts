import { BROWSER } from "esm-env";
import {
	type AverageHeightResult,
	calculateAverageHeight,
	type HeightCache,
	type VisibleRange,
} from "./virtualList.js";

export const calculateAverageHeightDebounced = (
	heightUpdateTimeout: ReturnType<typeof setTimeout> | null,
	visibleItems: VisibleRange,
	itemElements: ReadonlyArray<HTMLElement | null | undefined>,
	heightCache: HeightCache,
	lastMeasuredIndex: number,
	calculatedItemHeight: number,
	onUpdate: (result: AverageHeightResult) => void,
	debounceTime: number,
	dirtyItems: ReadonlySet<number>,
	currentTotalHeight = 0,
	currentValidCount = 0,
): ReturnType<typeof setTimeout> | null => {
	if (!BROWSER) return heightUpdateTimeout;
	const currentIndex = visibleItems.start;
	if (currentIndex === lastMeasuredIndex && dirtyItems.size === 0)
		return heightUpdateTimeout;

	if (heightUpdateTimeout) clearTimeout(heightUpdateTimeout);
	return setTimeout(() => {
		const result = calculateAverageHeight(
			itemElements,
			visibleItems,
			heightCache,
			calculatedItemHeight,
			dirtyItems,
			currentTotalHeight,
			currentValidCount,
		);
		if (
			Math.abs(result.newHeight - calculatedItemHeight) > 1 ||
			dirtyItems.size > 0
		) {
			onUpdate(result);
		}
	}, debounceTime);
};
