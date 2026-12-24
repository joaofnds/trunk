import { onTestFinished, vi } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { SHOW_DELAY_MS } from "../../lib/tooltip.js";
import { trackTooltips } from "../../lib/tooltips.js";

/** The page's tooltips, on a clock the test moves. */
export class TooltipPage {
	readonly #clock = new FakeScheduler();
	readonly stop = trackTooltips(this.#clock);

	static untilTestEnds(): TooltipPage {
		const page = new TooltipPage();
		onTestFinished(() => page.stop());
		return page;
	}

	/** Adds a button that carries `tooltip` to the page. */
	put(tooltip: string, shows?: "at-once" | "when-cut"): HTMLButtonElement {
		const trigger = document.createElement("button");
		trigger.dataset.tooltip = tooltip;
		if (shows) trigger.dataset.tooltipShows = shows;
		return document.body.appendChild(trigger);
	}

	/** Adds a pane around `trigger` that scrolls it, or, `visible`, only holds it. */
	hold(trigger: Element, overflow: "auto" | "visible"): HTMLElement {
		const pane = document.createElement("div");
		pane.style.overflow = overflow;
		trigger.replaceWith(pane);
		pane.appendChild(trigger);
		return pane;
	}

	/** Moves the pointer onto `trigger` and rests it there. */
	hover(trigger: Element): void {
		this.enter(trigger);
		this.rest();
	}

	/** Moves the keyboard focus to `trigger` and leaves it there. */
	focus(trigger: HTMLElement): void {
		trigger.focus();
		this.rest();
	}

	enter(trigger: Element): void {
		trigger.dispatchEvent(new MouseEvent("mouseenter"));
	}

	leave(trigger: Element, to: Element = document.body): void {
		trigger.dispatchEvent(new MouseEvent("mouseleave", { relatedTarget: to }));
	}

	press(trigger: Element, key: string): KeyboardEvent {
		const event = new KeyboardEvent("keydown", { key, cancelable: true });
		trigger.dispatchEvent(event);
		return event;
	}

	/** Lets the page stand for as long as a tooltip waits, or for `elapsedMs`. */
	rest(elapsedMs = SHOW_DELAY_MS): void {
		this.#clock.advanceBy(elapsedMs);
	}

	get tooltip(): HTMLElement | null {
		return document.querySelector<HTMLElement>(".tooltip-pop");
	}

	get text(): string | null {
		return this.tooltip?.textContent ?? null;
	}
}

/** What the tooltip reads once the pointer has rested on `trigger`, or null when
 *  none shows. */
export function tooltipOver(trigger: Element): string | null {
	const page = TooltipPage.untilTestEnds();
	page.hover(trigger);
	return page.text;
}

/** Draws `element` at `box`, since jsdom lays nothing out. `vi.restoreAllMocks()`
 *  undoes it. */
export function standAt(element: Element, box: DOMRect): void {
	vi.spyOn(element, "getBoundingClientRect").mockReturnValue(box);
}

/** Draws every element `height` tall, undone the same way. */
export function drawTall(height: number): void {
	vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(
		height,
	);
}
