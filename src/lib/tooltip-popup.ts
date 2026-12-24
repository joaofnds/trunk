import type { Scheduler } from "./scheduler.js";
import { tooltipPlace } from "./tooltip-place.js";

/** A tooltip on show: the text, as an element over the page beside its
 *  trigger. */
export class TooltipPopup {
	readonly #element = document.createElement("div");
	#scrolls = false;

	constructor(
		scheduler: Scheduler,
		private readonly trigger: HTMLElement,
		onpointerleave: (event: MouseEvent) => void,
	) {
		this.#element.className = "tooltip-pop";
		this.#element.addEventListener("mouseleave", onpointerleave);
		document.body.appendChild(this.#element);
		scheduler.requestFrame(() =>
			this.#element.classList.add("tooltip-pop-shown"),
		);
	}

	/** Whether the text is too tall for the window, so the reader scrolls it. */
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
		this.place();
	}

	/** Moves it to where its trigger is now. */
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
	}
}
