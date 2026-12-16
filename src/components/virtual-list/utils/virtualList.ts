/** Measured item heights by item index. */
export type HeightCache = Record<number, number>;

export interface VisibleRange {
	start: number;
	end: number;
}

export interface HeightChange {
	index: number;
	oldHeight: number;
	newHeight: number;
	delta: number;
}

export interface AverageHeightResult {
	newHeight: number;
	newLastMeasuredIndex: number;
	updatedHeightCache: HeightCache;
	clearedDirtyItems: Set<number>;
	newTotalHeight: number;
	newValidCount: number;
	heightChanges: HeightChange[];
}

/**
 * Validates a height value and returns it if valid, otherwise returns the fallback.
 *
 * A height is considered valid if it is a finite number greater than 0.
 * This utility consolidates the repeated pattern of height validation
 * found throughout the virtual list codebase.
 *
 * @param height - The height value to validate
 * @param fallback - The fallback value to use if height is invalid
 * @returns The validated height or the fallback value
 *
 * @example
 * ```typescript
 * const height = getValidHeight(heightCache[i], calculatedItemHeight)
 * // Returns heightCache[i] if valid, otherwise calculatedItemHeight
 * ```
 */
export const getValidHeight = (
	height: number | undefined,
	fallback: number,
): number =>
	height !== undefined && Number.isFinite(height) && height > 0
		? height
		: fallback;
/**
 * Clamps a numeric value to be within a specified range.
 *
 * This utility consolidates the repeated `Math.max(min, Math.min(max, value))`
 * pattern used throughout scroll calculations and positioning logic.
 *
 * @param value - The value to clamp
 * @param min - The minimum allowed value
 * @param max - The maximum allowed value
 * @returns The clamped value
 *
 * @example
 * ```typescript
 * const scrollTop = clampValue(targetScrollTop, 0, maxScrollTop)
 * // Ensures scrollTop is between 0 and maxScrollTop
 * ```
 */
export const clampValue = (value: number, min: number, max: number): number =>
	Math.max(min, Math.min(max, value));
/**
 * Determines the range of items that should be rendered in the virtual list.
 *
 * This function calculates which items should be visible based on the current scroll position
 * and viewport size. It includes a buffer zone to enable smooth scrolling
 * and prevent visible gaps during rapid scroll movements.
 *
 * @param scrollTop - Current scroll position in pixels
 * @param viewportHeight - Height of the visible area in pixels
 * @param itemHeight - Height of each list item in pixels
 * @param totalItems - Total number of items in the list
 * @param bufferSize - Number of items to render outside the visible area
 * @returns Range of indices to render
 */
export const calculateVisibleRange = (
	scrollTop: number,
	viewportHeight: number,
	itemHeight: number,
	totalItems: number,
	bufferSize: number,
	totalContentHeight: number,
	heightCache: HeightCache,
): VisibleRange => {
	const start = Math.floor(scrollTop / itemHeight);
	const end = Math.min(
		totalItems,
		start + Math.ceil(viewportHeight / itemHeight) + 1,
	);
	// Safeguard: ensure last item is fully visible when at max scroll
	const maxScrollTop = Math.max(0, totalContentHeight - viewportHeight);
	// Use strict tolerance to avoid premature bottom anchoring that leaves a visible gap
	const tolerance = Math.max(1, Math.floor(itemHeight * 0.25)); // pixels, adaptive for wrong initial sizes
	const isAtBottom = Math.abs(scrollTop - maxScrollTop) <= tolerance;
	if (isAtBottom) {
		// Pack from the end using measured heights when available: walk backward until viewport filled
		const adjustedEnd = totalItems;
		let startCore = adjustedEnd;
		let acc = 0;
		const getH = (i: number) => getValidHeight(heightCache[i], itemHeight);
		while (startCore > 0 && acc < viewportHeight) {
			const h = getH(startCore - 1);
			acc += h;
			startCore -= 1;
		}
		return {
			start: Math.max(0, startCore - bufferSize),
			end: adjustedEnd,
		};
	}
	// Add buffer to both ends
	const finalStart = Math.max(0, start - bufferSize);
	const finalEnd = Math.min(totalItems, end + bufferSize);
	return {
		start: finalStart,
		end: finalEnd,
	};
};
/**
 * Calculates the vertical offset that positions the rendered items within the
 * list, from the measured heights when available.
 *
 * @param visibleStart - Index of the first rendered item
 * @param itemHeight - Height of each list item in pixels
 * @returns The calculated transform Y value in pixels
 */
export const calculateTransformY = (
	visibleStart: number,
	itemHeight: number,
	heightCache: HeightCache,
): number => {
	const offset = getScrollOffsetForIndex(heightCache, itemHeight, visibleStart);
	return Math.max(0, Math.round(offset));
};
/**
 * Calculates the average height of visible items in a virtual list.
 *
 * This function optimizes performance by:
 * 1. Using a height cache to store measured item heights with dirty tracking
 * 2. Only measuring new items not in the cache
 * 3. Calculating a running average of all measured heights
 *
 * @param itemElements - Array of currently rendered item elements
 * @param visibleRange - Object containing the start index of visible items
 * @param heightCache - Cache of previously measured item heights
 * @param currentItemHeight - Current average item height being used
 *
 * @returns The new average height, last measured index, updated cache and the height changes
 *
 * @example
 * const result = calculateAverageHeight(
 *   itemElements,
 *   { start: 0 },
 *   {},
 *   40
 * )
 */
export const calculateAverageHeight = (
	itemElements: ReadonlyArray<HTMLElement | null | undefined>,
	visibleRange: VisibleRange,
	heightCache: HeightCache,
	currentItemHeight: number,
	dirtyItems: ReadonlySet<number>,
	currentTotalHeight = 0,
	currentValidCount = 0,
): AverageHeightResult => {
	const validElements = itemElements.filter((el): el is HTMLElement =>
		Boolean(el),
	);
	if (validElements.length === 0) {
		return {
			newHeight: currentItemHeight,
			newLastMeasuredIndex: visibleRange.start,
			updatedHeightCache: heightCache,
			clearedDirtyItems: new Set<number>(),
			newTotalHeight: currentTotalHeight,
			newValidCount: currentValidCount,
			heightChanges: [],
		};
	}
	const newHeightCache = { ...heightCache };
	const clearedDirtyItems = new Set<number>();
	const heightChanges: HeightChange[] = [];
	// Start with current running totals (O(1) instead of O(n))
	let totalValidHeight = currentTotalHeight;
	let validHeightCount = currentValidCount;
	// Process only dirty items if they exist, otherwise process all visible items
	if (dirtyItems.size > 0) {
		// Process only dirty items
		dirtyItems.forEach((itemIndex) => {
			const elementIndex = itemIndex - visibleRange.start;
			const element = validElements[elementIndex];
			if (element && elementIndex >= 0 && elementIndex < validElements.length) {
				try {
					// await tick()
					void element.offsetHeight;
					const height = element.getBoundingClientRect().height;
					const oldHeight = newHeightCache[itemIndex];
					if (Number.isFinite(height) && height > 0) {
						// Only update if height actually changed (use smaller tolerance for precision)
						if (!oldHeight || Math.abs(oldHeight - height) >= 0.1) {
							// Track the height change for scroll correction
							const actualOldHeight = oldHeight || currentItemHeight;
							const delta = height - actualOldHeight;
							heightChanges.push({
								index: itemIndex,
								oldHeight: actualOldHeight,
								newHeight: height,
								delta,
							});
							// Update running totals
							if (oldHeight && Number.isFinite(oldHeight) && oldHeight > 0) {
								// Replace old height with new height in running total
								totalValidHeight = totalValidHeight - oldHeight + height;
							} else {
								// Add new height to running total
								totalValidHeight += height;
								validHeightCount++;
							}
							newHeightCache[itemIndex] = height;
						}
					}
					clearedDirtyItems.add(itemIndex);
				} catch {
					// Skip invalid measurements but still clear from dirty
					clearedDirtyItems.add(itemIndex);
				}
			} else {
				clearedDirtyItems.add(itemIndex); // Still clear it from dirty items
			}
		});
	} else {
		// Original behavior: process all visible items
		validElements.forEach((el, i) => {
			const itemIndex = visibleRange.start + i;
			if (!newHeightCache[itemIndex]) {
				try {
					const height = el.getBoundingClientRect().height;
					if (Number.isFinite(height) && height > 0) {
						// Add new height to running totals
						totalValidHeight += height;
						validHeightCount++;
						newHeightCache[itemIndex] = height;
					}
				} catch {
					// Skip invalid measurements
				}
			}
		});
	}
	// O(1) average calculation using running totals!
	return {
		newHeight:
			validHeightCount > 0
				? totalValidHeight / validHeightCount
				: currentItemHeight,
		newLastMeasuredIndex: visibleRange.start,
		updatedHeightCache: newHeightCache,
		clearedDirtyItems,
		newTotalHeight: totalValidHeight,
		newValidCount: validHeightCount,
		heightChanges,
	};
};
/**
 * Calculates the scroll offset (in pixels) needed to bring a specific item into view in a virtual list.
 *
 * @param heightCache - Map of measured item heights
 * @param calculatedItemHeight - Estimated height for unmeasured items
 * @param idx - The index to scroll to (exclusive)
 * @returns The total offset in pixels from the top of the list to the start of the item at idx.
 */
export const getScrollOffsetForIndex = (
	heightCache: HeightCache,
	calculatedItemHeight: number,
	idx: number,
): number => {
	const safeIdx = Math.max(0, Math.floor(idx));
	let offset = 0;
	for (let i = 0; i < safeIdx; i++) {
		offset += getValidHeight(heightCache[i], calculatedItemHeight);
	}
	return offset;
};
