import type { Scheduler } from "../scheduler.js";
import { tooltipPlace } from "./tooltip-place.js";

export class TooltipPopup {
	static #drawn = 0;

	readonly #element = document.createElement("div");
	#scrolls = false;

	constructor(
		scheduler: Scheduler,
		private readonly trigger: HTMLElement,
		onpointerleave: (event: MouseEvent) => void,
	) {
		this.#element.className = "tooltip-pop";
		this.#element.id = `tooltip-${TooltipPopup.#drawn++}`;
		this.#element.setAttribute("role", "tooltip");
		this.#element.addEventListener("mouseleave", onpointerleave);
		document.body.appendChild(this.#element);
		scheduler.requestFrame(() =>
			this.#element.classList.add("tooltip-pop-shown"),
		);
	}

	get scrolls(): boolean {
		return this.#scrolls;
	}

	contains(node: Node): boolean {
		return this.#element.contains(node);
	}

	render(text: string): void {
		if (this.#element.textContent !== text) this.#element.textContent = text;
		this.#element.classList.toggle(
			"tooltip-pop-multiline",
			text.includes("\n"),
		);
		this.#describe(text);
		this.place();
	}

	place(): void {
		const { style, classList } = this.#element;
		style.maxHeight = "";
		const { left, top, maxHeight } = tooltipPlace(
			this.trigger.getBoundingClientRect(),
			{
				tooltip: {
					width: this.#element.offsetWidth,
					height: this.#element.offsetHeight,
				},
				viewport: { width: window.innerWidth, height: window.innerHeight },
			},
		);

		this.#scrolls = maxHeight !== null;
		classList.toggle("tooltip-pop-scrollable", this.#scrolls);
		if (maxHeight !== null) style.maxHeight = `${maxHeight}px`;
		style.left = `${left}px`;
		style.top = `${top}px`;
	}

	scrollPage(direction: 1 | -1): void {
		this.#element.scrollTop += direction * this.#element.clientHeight;
	}

	remove(): void {
		this.#element.remove();
		describeBy(this.trigger, this.#otherDescriptions());
	}

	/** A trigger whose label or description already is the text needs no second
	 *  reading of it. */
	#describe(text: string): void {
		const others = this.#otherDescriptions();
		const said = [
			this.trigger.getAttribute("aria-label"),
			...others.map((id) => document.getElementById(id)?.textContent),
		].includes(text);
		describeBy(this.trigger, said ? others : [...others, this.#element.id]);
	}

	#otherDescriptions(): string[] {
		const ids = this.trigger.getAttribute("aria-describedby")?.split(/\s+/);
		return ids?.filter((id) => id !== this.#element.id) ?? [];
	}
}

function describeBy(trigger: HTMLElement, ids: readonly string[]): void {
	if (ids.length > 0) trigger.setAttribute("aria-describedby", ids.join(" "));
	else trigger.removeAttribute("aria-describedby");
}
