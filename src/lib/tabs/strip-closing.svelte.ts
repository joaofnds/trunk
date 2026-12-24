import { SvelteMap } from "svelte/reactivity";
import { motionDuration } from "../motion-duration.js";
import { pixels, type StripElements } from "./strip-elements.js";
import type { StripFolds } from "./strip-folds.js";
import type { TabStrip } from "./tab-strip.js";
import type { TabInfo } from "./tab-types.js";

const RELEASE_MS = 150;
const RELEASE_ID = "release-tabs";

interface StripClosingView {
	readonly elements: StripElements;
	readonly folds: StripFolds;
	readonly strip: () => TabStrip<TabInfo>;
}

/** Holds the strip still while the user closes tabs one after another, so the
 *  next close lands under the pointer. The strip settles once it leaves. */
export class StripClosing {
	#width = $state<number>();
	#space = $state(0);
	readonly #gaps = new SvelteMap<string, number>();

	constructor(private readonly view: StripClosingView) {}

	/** The width every tab is held at, undefined while none is. */
	get width(): number | undefined {
		return this.#width;
	}

	/** The room the closed tabs leave at the strip's end. */
	get space(): number {
		return this.#space;
	}

	/** The room a closed group's chip leaves before the slot of this key. */
	gapBefore(key: string): number | undefined {
		return this.#gaps.get(key);
	}

	/** Keeps the space of a tab the user asked to close. It comes after the ask,
	 *  since a draft can refuse the close, and before the slot is gone. */
	reserve(tabId: string) {
		const { elements, folds, strip } = this.view;
		const tabs = strip().tabs;
		const refused = tabs.some(({ id }) => id === tabId);
		const emptied = tabs.length === 1 && tabs[0].fallback;
		if (refused || emptied) return;

		const slot = elements.tab(tabId)?.parentElement;
		if (!slot || folds.moving) return;

		if (this.#width === undefined) {
			this.#width = elements.selectedTab()?.getBoundingClientRect().width;
			this.#resume();
		}
		this.#space += slot.getBoundingClientRect().width;
		this.#reserveChip(tabId, slot);
	}

	/** Lets the strip go at once. */
	release() {
		this.#width = undefined;
		this.#space = 0;
		this.#gaps.clear();
	}

	/** Lets the strip go and eases the tabs into the space it kept. */
	settle() {
		if (this.#width === undefined) return;

		const duration = motionDuration(RELEASE_MS);
		if (duration) this.#easeOut({ width: this.#width, duration });

		this.release();
	}

	/** The last tab of a group takes its chip with it. Keeps that gap before the
	 *  next tab, so its close lands where the closed one's was. */
	#reserveChip(tabId: string, slot: HTMLElement) {
		const chip = slot.previousElementSibling;
		const next = slot.nextElementSibling;
		if (!(next instanceof HTMLElement) || !next.dataset.slotKey) return;

		let gap = this.#gaps.get(tabId) ?? 0;
		if (chip instanceof HTMLElement && this.#isDepartingChip(chip)) {
			const inset = pixels(getComputedStyle(next).paddingLeft);
			gap += chip.getBoundingClientRect().width - inset;
			this.#space += inset + pixels(getComputedStyle(slot).marginRight);
		}
		if (gap) this.#gaps.set(next.dataset.slotKey, gap);
	}

	#isDepartingChip({ dataset }: HTMLElement): boolean {
		const groups = this.view.strip().groups;
		return (
			dataset.kind === "chip" && !groups.some(({ id }) => id === dataset.id)
		);
	}

	/** Takes over from a strip still settling, at the widths it has reached. */
	#resume() {
		const elements = this.view.elements;
		const settling = elements.bar
			.getAnimations({ subtree: true })
			.filter(({ id }) => id === RELEASE_ID);
		if (settling.length === 0) return;

		this.#space = elements.end.getBoundingClientRect().width;
		for (const slot of elements.slots()) {
			const gap = pixels(getComputedStyle(slot).marginInlineStart);
			if (gap && slot.dataset.slotKey) {
				this.#gaps.set(slot.dataset.slotKey, gap);
			}
		}
		for (const animation of settling) animation.cancel();
	}

	#easeOut({
		width,
		duration,
	}: {
		readonly width: number;
		readonly duration: number;
	}) {
		const timing = { id: RELEASE_ID, duration, easing: "ease-out" };
		for (const slot of this.view.elements.slots()) {
			const gap = this.#gaps.get(slot.dataset.slotKey ?? "");
			if (gap) {
				slot.animate([{ marginInlineStart: `${gap}px`, offset: 0 }], timing);
			}
			if (slot.dataset.kind === "tab") {
				slot.animate([{ width: `${width}px`, offset: 0 }], timing);
			}
		}
		this.view.elements.end.animate(
			[{ width: `${this.#space}px`, offset: 0 }],
			timing,
		);
	}
}
