import { lastItem } from "../item-at.js";
import type { StripGeometry } from "./strip-drop.js";
import { chipKey } from "./strip-slots.js";

interface StripElementsView {
	readonly bar: () => HTMLElement;
	readonly end: () => HTMLElement;
	readonly activeTabId: () => string;
}

export class StripElements {
	constructor(private readonly view: StripElementsView) {}

	get bar(): HTMLElement {
		return this.view.bar();
	}

	get end(): HTMLElement {
		return this.view.end();
	}

	slots(): HTMLElement[] {
		return Array.from(
			this.bar.querySelectorAll<HTMLElement>(
				":scope > [data-slot-key]:not([inert])",
			),
		);
	}

	tab(tabId: string): HTMLElement | null {
		return this.bar.querySelector(`[data-tab-id="${tabId}"]`);
	}

	face(key: string): HTMLElement | null {
		return this.bar.querySelector(`[data-shown="${key}"]`);
	}

	chip(groupId: string): HTMLElement | null {
		return this.face(chipKey(groupId));
	}

	selectedTab(): HTMLElement | null {
		return this.tab(this.view.activeTabId());
	}

	focusSelectedTab(options?: FocusOptions) {
		this.#selectedButton()?.focus(options);
	}

	isInView(element: Element): boolean {
		const strip = this.bar.getBoundingClientRect();
		const { left, right } = element.getBoundingClientRect();

		return left < strip.right && right > strip.left;
	}

	geometry(): StripGeometry {
		const slots = this.slots();
		const bounds = this.bar.getBoundingClientRect();
		const { scrollLeft, clientLeft } = this.bar;
		const origin = bounds.left + clientLeft - scrollLeft;
		const places = slots.map((slot) => {
			const { width, left: paintedLeft } = slot.getBoundingClientRect();
			// offsetLeft tracks the flex position even while the slot slides.
			const left = origin + slot.offsetLeft;

			return { left, right: left + width, paintedLeft };
		});

		return {
			bounds,
			places,
			scrollLeft,
			trailingMargin: pixels(getComputedStyle(lastItem(slots)).marginRight),
		};
	}

	/** The furthest the strip scrolls. A translated tab can inflate scrollWidth,
	 *  so this measures the untransformed end, which also leaves fractional slot
	 *  widths for the browser to round only once. */
	scrollLimit(): number {
		const padding = pixels(getComputedStyle(this.bar).paddingRight);
		return Math.max(0, this.end.offsetLeft + padding - this.bar.clientWidth);
	}

	#selectedButton(): HTMLElement | null | undefined {
		return this.selectedTab()?.querySelector<HTMLElement>('[role="tab"]');
	}
}

export function scrollToSlot(element: Element) {
	element.scrollIntoView({ block: "nearest", inline: "nearest" });
}

export function pixels(length: string): number {
	return Number.parseFloat(length);
}
