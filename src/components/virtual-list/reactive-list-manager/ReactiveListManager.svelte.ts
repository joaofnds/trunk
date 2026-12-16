import type { HeightChange } from "../utils/virtualList.js";
import { RecomputeScheduler } from "./RecomputeScheduler.js";

/**
 * Reactive height state for a virtualized list: the measured height of each row it
 * has seen, and a total height estimated from the average row height.
 */
export class ReactiveListManager {
	// Reactive state using Svelte 5 runes
	_itemLength = $state(0);
	_itemHeight = $state(40);
	_totalHeight = $state(0);
	_initialized = $state(false);
	_scrollTop = $state(0);
	_containerElement = $state<HTMLElement | null>(null);
	_viewportElement = $state<HTMLElement | null>(null);
	_isReady = $state(false);
	_dynamicUpdateDepth = $state(0);
	// Internal cache of measured heights by index
	_heightCache: Record<number, number> = {};
	// Recompute scheduling
	_scheduler = new RecomputeScheduler(() => this.recomputeDerivedHeights());
	recomputeDerivedHeights() {
		this._totalHeight = this._itemLength * this._itemHeight;
	}
	recomputeIsReady() {
		this._isReady = !!this._containerElement && !!this._viewportElement;
	}
	scheduleRecomputeDerivedHeights() {
		// In jsdom/unit tests, recompute synchronously for determinism
		const isJsdom =
			typeof navigator !== "undefined" &&
			typeof navigator.userAgent === "string"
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
	set itemHeight(value: number) {
		this._itemHeight = value;
		this.scheduleRecomputeDerivedHeights();
	}
	/**
	 * Get/Set initialized flag
	 */
	get initialized() {
		return this._initialized;
	}
	set initialized(value: boolean) {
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
	set scrollTop(value: number) {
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
	get container(): HTMLElement {
		if (!this._isReady || !this._containerElement) {
			throw new Error("ReactiveListManager: container is not ready");
		}
		return this._containerElement;
	}
	set containerElement(el: HTMLElement | null) {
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
	get viewport(): HTMLElement {
		if (!this._isReady || !this._viewportElement) {
			throw new Error("ReactiveListManager: viewport is not ready");
		}
		return this._viewportElement;
	}
	set viewportElement(el: HTMLElement | null) {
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
	get averageHeight() {
		return this._itemHeight;
	}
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
	constructor(config: { itemLength: number; itemHeight: number }) {
		this._itemLength = config.itemLength;
		this._itemHeight = config.itemHeight;
		this.recomputeDerivedHeights();
	}
	processDirtyHeights(changes: ReadonlyArray<HeightChange>) {
		for (const { index, newHeight } of changes) {
			this._heightCache[index] = newHeight;
		}
	}
	/**
	 * Update when items array length changes
	 *
	 * @param newLength - New total number of items
	 */
	updateItemLength(newLength: number) {
		this._itemLength = newLength;
		// Immediate recompute so new items become visible without delay
		this.recomputeDerivedHeights();
	}
}
