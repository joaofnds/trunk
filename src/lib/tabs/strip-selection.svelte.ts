import { untrack } from "svelte";
import { type StripElements, scrollToSlot } from "./strip-elements.js";
import type { StripFolds } from "./strip-folds.js";

interface StripSelectionView {
	readonly elements: StripElements;
	readonly folds: StripFolds;
	readonly activeTabId: () => string;
	/** Changes whenever a slot may stand elsewhere than it did. */
	readonly layout: () => string;
	/** Whether the strip keeps the space of tabs closed under the pointer. */
	readonly closing: () => boolean;
	readonly dragging: () => boolean;
}

/** Keeps the selected tab in view as the strip changes around it. */
export class StripSelection {
	/** Whether the user had the tab in view before a fold, which then holds. */
	#wasInView = true;
	#moved: string | null = null;

	constructor(private readonly view: StripSelectionView) {
		$effect(() => this.#followSize());
		$effect(() => this.#followLayout());
	}

	reveal() {
		const selected = this.view.elements.selectedTab();
		if (selected) scrollToSlot(selected);
	}

	/** Shows the slot with this key, rather than the selected tab, once the strip
	 *  has moved. */
	revealMoved(key: string) {
		this.#moved = key;
	}

	/** Notes whether the tab is in view. A fold of its own group always shows it. */
	beforeFold(members: readonly string[]) {
		const { elements, activeTabId } = this.view;
		const selected = elements.selectedTab();
		this.#wasInView =
			members.includes(activeTabId()) ||
			(selected !== null && elements.isInView(selected));
	}

	duringFold() {
		if (this.#wasInView && !this.view.dragging()) this.reveal();
	}

	afterFold() {
		if (this.view.dragging()) return;

		if (this.#wasInView) this.reveal();
		this.#wasInView = true;
	}

	/** A window resize or a change to the toolbar can push the tab out of view. */
	#followSize() {
		const { elements, folds, activeTabId, closing } = this.view;
		void activeTabId();
		const selected = elements.selectedTab();
		if (!selected) return;

		if (!folds.moving && !untrack(closing)) scrollToSlot(selected);

		const observer = new ResizeObserver(() => {
			if (this.#wasInView && !folds.moving && !closing()) {
				scrollToSlot(selected);
			}
		});
		observer.observe(elements.bar);
		observer.observe(selected);

		return () => observer.disconnect();
	}

	/** A group can shift the tab without resizing it. */
	#followLayout() {
		const { elements, folds, layout, closing } = this.view;
		void layout();

		const moved = this.#moved;
		this.#moved = null;
		if (moved !== null) {
			const face = elements.face(moved);
			if (face) scrollToSlot(face);
			return;
		}

		if (untrack(closing) || folds.requested !== null || folds.moving) return;

		untrack(() => this.reveal());
	}
}
