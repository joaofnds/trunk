// @ts-nocheck
import { clampValue, getScrollOffsetForIndex } from "./virtualList.js";
/**
 * Calculates the scroll target for aligning an item to a specific edge.
 *
 * @param {number} itemTop - The top position of the item in pixels
 * @param {number} itemBottom - The bottom position of the item in pixels
 * @param {number} scrollTop - Current scroll position in pixels
 * @param {number} viewportHeight - Height of the viewport in pixels
 * @param {'top' | 'bottom' | 'nearest'} align - The alignment mode
 * @returns {number | null} The scroll target position, or null if item is already visible (for 'nearest')
 */
export const alignToEdge = (itemTop, itemBottom, scrollTop, viewportHeight, align) => {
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
 * @param {number} itemTop - The top position of the item in pixels
 * @param {number} itemBottom - The bottom position of the item in pixels
 * @param {number} scrollTop - Current scroll position in pixels
 * @param {number} viewportHeight - Height of the viewport in pixels
 * @returns {number} The scroll target position aligned to nearest edge
 *
 * @example
 * ```typescript
 * // For a visible item, align to whichever edge is closer
 * const scrollTarget = alignVisibleToNearestEdge(400, 450, 200, 400)
 * viewportElement.scrollTo({ top: scrollTarget })
 * ```
 */
export const alignVisibleToNearestEdge = (itemTop, itemBottom, scrollTop, viewportHeight) => {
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
 * @returns {number | null} The target scroll position in pixels, or null if no
 *     scroll is needed (item already visible with 'nearest' alignment).
 */
export const calculateScrollTarget = (params) => {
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
  const itemTop = getScrollOffsetForIndex(heightCache, calculatedItemHeight, targetIndex);
  const itemBottom = getScrollOffsetForIndex(heightCache, calculatedItemHeight, targetIndex + 1);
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
  if (align === "top" || align === "bottom" || align === "nearest") {
    return alignToEdge(itemTop, itemBottom, scrollTop, height, align);
  }
  return null;
};
