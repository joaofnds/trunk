import { onTestFinished } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { SHOW_DELAY_MS } from "../../lib/tooltip/tooltip.js";
import { trackTooltips } from "../../lib/tooltip/tooltips.js";
import {
	redefineUntilTestEnds,
	replaceUntilTestEnds,
} from "./replace-until-test-ends.js";

const TOOLTIP = '[role="tooltip"]';

export class TooltipPage {
	readonly #clock = new FakeScheduler();
	readonly stop = trackTooltips(this.#clock);

	static untilTestEnds(): TooltipPage {
		const page = new TooltipPage();
		onTestFinished(() => page.stop());

		return page;
	}

	put(tooltip: string, shows?: "at-once" | "when-cut"): HTMLButtonElement {
		const trigger = document.createElement("button");
		trigger.dataset.tooltip = tooltip;
		if (shows) trigger.dataset.tooltipShows = shows;

		return document.body.appendChild(trigger);
	}

	/** Opens a dialog over the page and hands back the field in it. */
	openDialog(): HTMLInputElement {
		const dialog = document.createElement("dialog");
		dialog.open = true;
		document.body.appendChild(dialog);

		return dialog.appendChild(document.createElement("input"));
	}

	hold(trigger: Element, overflow: "auto" | "visible"): HTMLElement {
		const pane = document.createElement("div");
		pane.style.overflow = overflow;
		trigger.replaceWith(pane);
		pane.appendChild(trigger);

		return pane;
	}

	hover(trigger: Element): void {
		this.enter(trigger);
		this.rest();
	}

	focus(trigger: HTMLElement): void {
		trigger.focus();
		this.rest();
	}

	enter(target: Element, from: Element = document.body): void {
		target.dispatchEvent(
			new MouseEvent("mouseover", { bubbles: true, relatedTarget: from }),
		);
	}

	leave(trigger: Element, to: Element = document.body): void {
		trigger.dispatchEvent(new MouseEvent("mouseleave", { relatedTarget: to }));
	}

	/** As a browser does it: the press, then the focus it brings. */
	pressMouse(trigger: HTMLElement): void {
		trigger.dispatchEvent(new MouseEvent("mousedown", { bubbles: true }));
		trigger.focus();
	}

	press(trigger: Element, key: string): KeyboardEvent {
		const event = new KeyboardEvent("keydown", { key, cancelable: true });
		trigger.dispatchEvent(event);

		return event;
	}

	rest(elapsedMs = SHOW_DELAY_MS): void {
		this.#clock.advanceBy(elapsedMs);
	}

	get tooltip(): HTMLElement | null {
		return document.querySelector<HTMLElement>(TOOLTIP);
	}

	get texts(): (string | null)[] {
		return Array.from(
			document.querySelectorAll(TOOLTIP),
			(tooltip) => tooltip.textContent,
		);
	}

	get text(): string | null {
		return this.tooltip?.textContent ?? null;
	}
}

export function tooltipOver(trigger: Element): string | null {
	const page = TooltipPage.untilTestEnds();
	page.hover(trigger);

	return page.text;
}

export function standAt(element: Element, box: DOMRect): void {
	replaceUntilTestEnds(element, "getBoundingClientRect", () => box);
}

export function drawTall(height: number): void {
	redefineUntilTestEnds(HTMLElement.prototype, "offsetHeight", {
		get: () => height,
	});
}
