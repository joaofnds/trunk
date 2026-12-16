import {
	clampValue,
	getScrollOffsetForIndex,
	type HeightCache,
} from "./virtualList.js";

export type ScrollAlign = "auto" | "top" | "bottom" | "nearest";

interface ScrollTargetParams {
	align: ScrollAlign;
	targetIndex: number;
	calculatedItemHeight: number;
	height: number;
	scrollTop: number;
	firstVisibleIndex: number;
	lastVisibleIndex: number;
	heightCache: HeightCache;
}

/**
 * Calculates the scroll target for aligning an item to a specific edge.
 *
 * @param itemTop - The top position of the item in pixels
 * @param itemBottom - The bottom position of the item in pixels
 * @param scrollTop - Current scroll position in pixels
 * @param viewportHeight - Height of the viewport in pixels
 * @param align - The alignment mode
 * @returns The scroll target position, or null if item is already visible (for 'nearest')
 */
export const alignToEdge = (
	itemTop: number,
	itemBottom: number,
	scrollTop: number,
	viewportHeight: number,
	align: Exclude<ScrollAlign, "auto">,
): number | null => {
	if (align === "top") {
		return itemTop;
	}
	if (align === "bottom") {
		return clampValue(itemBottom - viewportHeight, 0, Infinity);
	}
	// 'nearest' alignment
	const viewportBottom = scrollTop + viewportHeight;
	const isVisible = itemTop < viewportBottom && itemBottom > scrollTop;
	if (isVisible) {
		// Already visible, no scroll needed
		return null;
	}
	// Not visible - align to nearest edge
	const distanceToTop = Math.abs(scrollTop - itemTop);
	const distanceToBottom = Math.abs(viewportBottom - itemBottom);
	return distanceToTop < distanceToBottom
		? itemTop
		: clampValue(itemBottom - viewportHeight, 0, Infinity);
};
/**
 * Calculates the scroll target for aligning a visible item to its nearest edge.
 *
 * Unlike alignToEdge with 'nearest', this always returns a scroll position
 * even when the item is visible. Used for 'auto' alignment mode when item
 * is within the visible range.
 *
 * @param itemTop - The top position of the item in pixels
 * @param itemBottom - The bottom position of the item in pixels
 * @param scrollTop - Current scroll position in pixels
 * @param viewportHeight - Height of the viewport in pixels
 * @returns The scroll target position aligned to nearest edge
 *
 * @example
 * ```typescript
 * // For a visible item, align to whichever edge is closer
 * const scrollTarget = alignVisibleToNearestEdge(400, 450, 200, 400)
 * viewportElement.scrollTo({ top: scrollTarget })
 * ```
 */
export const alignVisibleToNearestEdge = (
	itemTop: number,
	itemBottom: number,
	scrollTop: number,
	viewportHeight: number,
): number => {
	const viewportBottom = scrollTop + viewportHeight;
	const distanceToTop = Math.abs(scrollTop - itemTop);
	const distanceToBottom = Math.abs(viewportBottom - itemBottom);
	return distanceToTop < distanceToBottom
		? itemTop
		: clampValue(itemBottom - viewportHeight, 0, Infinity);
};
/**
 * Calculates the target scroll position for scrolling to a specific item index,
 * for the alignment options auto, top, bottom and nearest.
 *
 * @returns The target scroll position in pixels, or null if no
 *     scroll is needed (item already visible with 'nearest' alignment).
 */
export const calculateScrollTarget = (
	params: ScrollTargetParams,
): number | null => {
	const {
		align,
		targetIndex,
		calculatedItemHeight,
		height,
		scrollTop,
		firstVisibleIndex,
		lastVisibleIndex,
		heightCache,
	} = params;
	// Calculate item boundaries
	const itemTop = getScrollOffsetForIndex(
		heightCache,
		calculatedItemHeight,
		targetIndex,
	);
	const itemBottom = getScrollOffsetForIndex(
		heightCache,
		calculatedItemHeight,
		targetIndex + 1,
	);
	if (align === "auto") {
		// If item is above the viewport, align to top
		if (targetIndex < firstVisibleIndex) {
			return alignToEdge(itemTop, itemBottom, scrollTop, height, "top");
		}
		// If item is below the viewport, align to bottom
		else if (targetIndex > lastVisibleIndex - 1) {
			return alignToEdge(itemTop, itemBottom, scrollTop, height, "bottom");
		} else {
			// Item is visible - align to nearest edge (always returns a value)
			return alignVisibleToNearestEdge(itemTop, itemBottom, scrollTop, height);
		}
	}
	return alignToEdge(itemTop, itemBottom, scrollTop, height, align);
};
