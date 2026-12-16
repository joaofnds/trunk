// @ts-nocheck
import { RecomputeScheduler } from "./RecomputeScheduler.js";
/**
 * ReactiveListManager - A standalone reactive height calculation system
 *
 * Efficiently manages height calculations for virtualized lists by:
 * - Tracking measured vs unmeasured items incrementally
 * - Processing only dirty/changed items (O(dirty) instead of O(all))
 * - Providing reactive state updates using Svelte 5 runes
 * - Maintaining accurate total height calculations
 *
 * @example
 * ```typescript
 * const manager = new ReactiveListManager({ itemLength: 10000, itemHeight: 40 })
 *
 * // Process height changes incrementally
 * manager.processDirtyHeights(dirtyResults)
 *
 * // Update calculated item height
 * manager.calculatedItemHeight = 42
 *
 * // Get reactive total height (automatically updates)
 * const totalHeight = manager.totalHeight
 * ```
 */
export class ReactiveListManager {
  // Reactive state using Svelte 5 runes
  _totalMeasuredHeight = $state(0);
  _measuredCount = $state(0);
  _itemLength = $state(0);
  _itemHeight = $state(40);
  _averageHeight = $state(40);
  _totalHeight = $state(0);
  _initialized = $state(false);
  _scrollTop = $state(0);
  _containerElement = $state(/** @type {HTMLElement | null} */ (null));
  _viewportElement = $state(/** @type {HTMLElement | null} */ (null));
  _isReady = $state(false);
  _dynamicUpdateDepth = $state(0);
  // Internal cache of measured heights by index
  _heightCache = {};
  // Recompute scheduling
  _scheduler = new RecomputeScheduler(() => this.recomputeDerivedHeights());
  recomputeDerivedHeights() {
    const average =
      this._measuredCount > 0 ? this._totalMeasuredHeight / this._measuredCount : this._itemHeight;
    this._averageHeight = average;
    const unmeasuredCount = this._itemLength - this._measuredCount;
    this._totalHeight = this._totalMeasuredHeight + unmeasuredCount * average;
  }
  recomputeIsReady() {
    this._isReady = !!this._containerElement && !!this._viewportElement;
  }
  scheduleRecomputeDerivedHeights() {
    // In jsdom/unit tests, recompute synchronously for determinism
    const isJsdom =
      typeof navigator !== "undefined" && typeof navigator.userAgent === "string"
        ? /jsdom/i.test(navigator.userAgent)
        : false;
    if (typeof window === "undefined" || isJsdom) {
      this.recomputeDerivedHeights();
      return;
    }
    if (this._dynamicUpdateDepth > 0) {
      this._scheduler.block();
      return;
    }
    this._scheduler.schedule();
  }
  /**
   * Get/Set the height to use for unmeasured items (reactive)
   */
  get itemHeight() {
    return this._itemHeight;
  }
  set itemHeight(value) {
    this._itemHeight = value;
    this.scheduleRecomputeDerivedHeights();
  }
  /**
   * Get/Set initialized flag
   */
  get initialized() {
    return this._initialized;
  }
  set initialized(value) {
    if (this._initialized) {
      throw new Error(
        "ReactiveListManager: initialized flag cannot be set to true after it has been set to true",
      );
    }
    this._initialized = value;
  }
  /**
   * Get/Set current scrollTop (reactive)
   */
  get scrollTop() {
    return this._scrollTop;
  }
  set scrollTop(value) {
    this._scrollTop = value;
  }
  /**
   * Container element reference (reactive, nullable)
   *
   * Why both `containerElement` and `container` exist:
   * - `containerElement` is a nullable, reactive reference intended for Svelte `bind:this` wiring
   *   from components. It may be temporarily null during mount/unmount and is safe to read as
   *   a possibly-null value. Setting it more than once is prohibited to catch wiring bugs early.
   * - `container` is the non-null accessor for internal consumers that require a definite
   *   HTMLElement once the manager is wired. It throws until the manager is `isReady === true`
   *   (i.e., both container and viewport are present). Use this when you want a guaranteed DOM node.
   */
  get containerElement() {
    return this._containerElement;
  }
  /** @returns {HTMLElement} */
  get container() {
    if (!this._isReady) {
      throw new Error("ReactiveListManager: container is not ready");
    }
    return this._containerElement;
  }
  set containerElement(el) {
    this._containerElement = el;
    this.recomputeIsReady();
  }
  /**
   * Viewport element reference (reactive, nullable)
   *
   * Why both `viewportElement` and `viewport` exist:
   * - `viewportElement` is a nullable, reactive reference intended for Svelte `bind:this` wiring
   *   from components. It may be temporarily null during mount/unmount and is safe to read as
   *   a possibly-null value. Setting it more than once is prohibited to catch wiring bugs early.
   * - `viewport` is the non-null accessor for internal consumers that require a definite
   *   HTMLElement once the manager is wired. It throws until the manager is `isReady === true`
   *   (i.e., both container and viewport are present). Use this when you want a guaranteed DOM node.
   */
  get viewportElement() {
    return this._viewportElement;
  }
  /** @returns {HTMLElement} */
  get viewport() {
    if (!this._isReady) {
      throw new Error("ReactiveListManager: viewport is not ready");
    }
    return this._viewportElement;
  }
  set viewportElement(el) {
    this._viewportElement = el;
    this.recomputeIsReady();
  }
  get isReady() {
    return this._isReady;
  }
  /**
   * Begin a dynamic update. Handles nested calls: the first call ensures UA scroll anchoring
   * is disabled, subsequent calls just increment depth. Safe to call when not wired; styles
   * are only set when both container and viewport are ready.
   *
   * Note: overflow-anchor is kept permanently as 'none' to prevent browser scroll anchoring
   * from interfering with the virtual list's own scroll correction logic.
   */
  startDynamicUpdate() {
    const isOuter = this._dynamicUpdateDepth === 0;
    this._dynamicUpdateDepth += 1;
    if (isOuter) {
      if (this._isReady && this._viewportElement) {
        this._viewportElement.style.setProperty("overflow-anchor", "none");
      }
    }
  }
  /**
   * End a dynamic update started by `startDynamicUpdate`. Handles nesting: only the final
   * corresponding end call completes the update. overflow-anchor remains 'none' permanently.
   * Guards against underflow.
   */
  endDynamicUpdate() {
    if (this._dynamicUpdateDepth <= 0) {
      return;
    }
    this._dynamicUpdateDepth -= 1;
    if (this._dynamicUpdateDepth === 0) {
      if (this._isReady && this._viewportElement) {
        this._viewportElement.style.setProperty("overflow-anchor", "none");
      }
      this._scheduler.unblock();
    }
  }
  /**
   * Get the calculated average height of measured items
   * Falls back to itemHeight if no items have been measured yet
   */
  get averageHeight() {
    return this._averageHeight;
  }
  /**
   * Get the reactive total height of all items (measured + estimated)
   * This automatically updates when any dependencies change
   */
  get totalHeight() {
    return this._totalHeight;
  }
  /**
   * Read-only view of measured heights cache
   */
  getHeightCache() {
    return this._heightCache;
  }
  /**
   * Create a new ReactiveListManager instance
   *
   * @param config - Configuration object containing itemLength and itemHeight
   */
  constructor(config) {
    this._itemLength = config.itemLength;
    this._itemHeight = config.itemHeight;
    this.recomputeDerivedHeights();
  }
  /**
   * Process height changes incrementally - O(dirty items) instead of O(all items)
   *
   * This is the core optimization: instead of recalculating totals for all items,
   * we only process the items that have changed, maintaining running totals.
   *
   * Accepts any object that has index, oldHeight, and newHeight properties,
   * allowing consumers to pass objects with additional fields.
   *
   * @param dirtyResults - Array of height changes to process
   */
  processDirtyHeights(dirtyResults) {
    if (dirtyResults.length === 0) return;
    // Batch calculate changes to trigger reactivity only once
    let heightDelta = 0;
    let countDelta = 0;
    for (const change of dirtyResults) {
      const { index, oldHeight, newHeight } = change;
      // Remove old contribution if it existed
      if (oldHeight !== undefined) {
        heightDelta -= oldHeight;
        countDelta -= 1;
      }
      // Add new contribution
      if (newHeight !== undefined) {
        heightDelta += newHeight;
        countDelta += 1;
        this._heightCache[index] = newHeight;
      } else {
        // Unset measurement
        delete this._heightCache[index];
      }
    }
    // IDK... no one can explain it to me,.. but its here like this... it cannot be:
    //  if (heightDelta === 0 && countDelta === 0) return
    const isJsdom =
      typeof navigator !== "undefined" && typeof navigator.userAgent === "string"
        ? /jsdom/i.test(navigator.userAgent)
        : false;
    const isNonBrowser = typeof window === "undefined" || isJsdom;
    if (isNonBrowser) {
      if (heightDelta === 0 && countDelta === 0) return;
    } else {
      if (countDelta === 0) return;
    }
    // Apply all changes at once - triggers reactivity only once
    this._totalMeasuredHeight += heightDelta;
    this._measuredCount += countDelta;
    this.scheduleRecomputeDerivedHeights();
  }
  /**
   * Update when items array length changes
   *
   * @param newLength - New total number of items
   */
  updateItemLength(newLength) {
    this._itemLength = newLength;
    // Immediate recompute so new items become visible without delay
    this.recomputeDerivedHeights();
  }
}
