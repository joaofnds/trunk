import { keyChord } from "../keyboard.js";
import { type StripElements, scrollToSlot } from "./strip-elements.js";
import type { Slot } from "./strip-slots.js";

interface StripFocusView {
	readonly elements: StripElements;
	readonly slots: () => readonly Slot[];
	readonly activeTabId: () => string;
	/** Whether the strip cuts a slot off or has scrolled it away. */
	readonly isCut: (key: string) => boolean;
	readonly onactivate: (tabId: string) => void;
}

/** Walks the strip with the keys, and keeps the focus in it as slots go. */
export class StripFocus {
	/** The chip that holds the focus. Arrowing onto one leaves the repository
	 *  selected, so it borrows the strip's one Tab stop until the focus leaves
	 *  it, and Tab exits in either direction. */
	#chip = $state<string>();
	#focused: HTMLElement | null = null;
	#followsSelection = false;

	constructor(private readonly view: StripFocusView) {
		$effect.pre(() => this.#beforeSlotsChange());
		$effect(() => this.#afterSlotsChange());
	}

	/** The key of the slot Tab stops at. */
	get stop(): string {
		return this.#chip ?? this.view.activeTabId();
	}

	enter(event: FocusEvent) {
		const target = event.target;
		if (!(target instanceof HTMLElement)) return;

		const slot = target.closest<HTMLElement>(".strip-slot");
		const key = slot?.dataset.slotKey;
		this.#chip = slot?.dataset.kind === "tab" ? undefined : key;
		if (!slot || !key || !target.matches(":focus-visible")) return;

		if (this.view.isCut(key)) scrollToSlot(slot);
	}

	leave() {
		this.#chip = undefined;
	}

	navigate(event: KeyboardEvent) {
		const target = event.target;
		if (!(target instanceof HTMLElement) || target.closest(".tab-close")) {
			return;
		}

		const slots = this.view.elements.slots();
		const index = slots.findIndex((each) => each.contains(target));
		if (index < 0) return;

		const next = destination(keyChord(event), { count: slots.length, index });
		if (next === null) return;

		event.preventDefault();
		const slot = slots[next];
		if (slot === undefined) return;

		const { id, kind } = slot.dataset;
		if (kind === "tab" && id) this.view.onactivate(id);
		slot.querySelector<HTMLElement>("button")?.focus();
	}

	/** Notes what holds the focus, and whether it goes with the selection. A slot
	 *  can stay on screen on its way out after it has left the strip. */
	#beforeSlotsChange() {
		const slots = this.view.slots();
		const activeElement = document.activeElement;
		this.#focused =
			activeElement instanceof HTMLElement &&
			activeElement.closest('[role="tablist"]') === this.view.elements.bar
				? activeElement
				: null;
		if (!this.#focused) return;

		const slot = this.#focused.closest<HTMLElement>(".strip-slot");
		this.#followsSelection =
			this.#focused.getAttribute("aria-selected") === "true" ||
			!slots.some(({ key }) => key === slot?.dataset.slotKey);
	}

	#afterSlotsChange() {
		void this.view.slots();
		const focused = this.#focused;
		const activeElement = document.activeElement;
		if (!focused) return;
		if (activeElement !== document.body && activeElement !== focused) return;

		if (this.#followsSelection || !focused.isConnected) {
			this.view.elements.focusSelectedTab({ preventScroll: true });
		} else if (activeElement !== focused) {
			focused.focus({ preventScroll: true });
		}
	}
}

/** The index a key moves to from `index`, past either end when there is none
 *  that way, or null for a key that moves nowhere. */
function destination(
	key: string,
	{ count, index }: { readonly count: number; readonly index: number },
): number | null {
	switch (key) {
		case "ArrowLeft":
			return index - 1;
		case "ArrowRight":
			return index + 1;
		case "Home":
			return 0;
		case "End":
			return count - 1;
		default:
			return null;
	}
}
