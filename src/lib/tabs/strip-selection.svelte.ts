import { untrack } from "svelte";
import { type StripElements, scrollToSlot } from "./strip-elements.js";
import type { StripFolds } from "./strip-folds.js";

interface StripSelectionView {
	readonly elements: StripElements;
	readonly folds: StripFolds;
	readonly activeTabId: () => string;
	readonly layout: () => string;
	readonly closing: () => boolean;
	readonly dragging: () => boolean;
}

export class StripSelection {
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

	revealMoved(key: string) {
		this.#moved = key;
	}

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

		if (untrack(closing) || folds.requestedDuration !== null || folds.moving) {
			return;
		}

		untrack(() => this.reveal());
	}
}
