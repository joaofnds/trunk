import { realScheduler, type Scheduler } from "./scheduler.js";
import { textOverrun } from "./text-overrun.js";
import { TooltipPopup } from "./tooltip-popup.js";

export const SHOW_DELAY_MS = 300;

interface TooltipHandle {
	update(next: string): void;
	destroy(): void;
}

/** Shows a text beside an element while it is pointed at or focused, since the
 *  delay of the browser's own `title` cannot be shortened. The element's
 *  `aria-label` stays its accessible name. */
export function tooltip(node: HTMLElement, text: string): TooltipHandle {
	return attach(node, text, {
		delayMs: SHOW_DELAY_MS,
		scheduler: realScheduler,
	});
}

/** A tooltip that shows as the pointer enters, for a mark that names nothing
 *  until it is pointed at. */
export function promptTooltip(node: HTMLElement, text: string): TooltipHandle {
	return attach(node, text, { delayMs: 0, scheduler: realScheduler });
}

/** A tooltip carrying a cell's full text, shown only while the cell cuts it. */
export function cutTooltip(node: HTMLElement, text: string): TooltipHandle {
	return attach(node, text, {
		delayMs: SHOW_DELAY_MS,
		scheduler: realScheduler,
		isWanted: () => textOverrun(node) > 0,
	});
}

interface TooltipOptions {
	readonly delayMs: number;
	readonly scheduler: Scheduler;
	readonly isWanted?: () => boolean;
}

/** Svelte calls an action's functions on their own, so they carry the tooltip
 *  with them. */
function attach(
	node: HTMLElement,
	text: string,
	options: TooltipOptions,
): TooltipHandle {
	const shown = new Tooltip(node, text, options);
	return {
		update: (next) => shown.update(next),
		destroy: () => shown.destroy(),
	};
}

class Tooltip {
	readonly #attached = new AbortController();
	#popup: TooltipPopup | null = null;
	#pending: number | undefined;
	/** Ends following the page while the reader is on the trigger, or null while
	 *  they are elsewhere. */
	#attending: AbortController | null = null;

	constructor(
		private readonly node: HTMLElement,
		private text: string,
		private readonly options: TooltipOptions,
	) {
		const { signal } = this.#attached;
		const show = () => this.#scheduleShow();
		const hide = () => this.#hide();

		node.addEventListener("mouseenter", show, { signal });
		node.addEventListener("mouseleave", (e) => this.#leave(e), { signal });
		node.addEventListener("focus", show, { signal });
		node.addEventListener("blur", hide, { signal });
		node.addEventListener("click", hide, { signal });
		node.addEventListener("keydown", (e) => this.#readReport(e), { signal });
	}

	update(next: string): void {
		this.text = next;
		this.#refresh();
	}

	destroy(): void {
		this.#hide();
		this.#attached.abort();
	}

	#scheduleShow(): void {
		this.#cancelShow();
		const { delayMs, scheduler } = this.options;
		if (delayMs === 0) this.#show();
		else this.#pending = scheduler.setTimeout(() => this.#show(), delayMs);
	}

	#cancelShow(): void {
		if (this.#pending !== undefined)
			this.options.scheduler.clearTimeout(this.#pending);
		this.#pending = undefined;
	}

	#show(): void {
		this.#attending?.abort();
		this.#attending = new AbortController();
		const { signal } = this.#attending;
		window.addEventListener("resize", () => this.#refresh(), { signal });
		window.addEventListener("scroll", (event) => this.#followScroll(event), {
			capture: true,
			signal,
		});
		this.#refresh();
	}

	#hide(): void {
		this.#cancelShow();
		this.#attending?.abort();
		this.#attending = null;
		this.#removePopup();
	}

	#refresh(): void {
		if (!this.#attending) return;

		const wanted = this.options.isWanted?.() ?? true;
		if (!this.text.trim() || !wanted) {
			this.#removePopup();
			return;
		}

		this.#popup ??= new TooltipPopup(
			this.options.scheduler,
			this.node,
			(event) => this.#leave(event),
		);
		this.#popup.render(this.text);
	}

	#removePopup(): void {
		this.#popup?.remove();
		this.#popup = null;
	}

	/** Moves the tooltip with its trigger as a pane holding it scrolls, and
	 *  hides it once the pane scrolls the trigger out of view, where it would
	 *  float beside the pane with nothing under it. */
	#followScroll(event: Event): void {
		const pane = event.target;
		if (!(pane instanceof Node) || !pane.contains(this.node)) return;

		if (pane instanceof Element && scrolledOut(this.node, pane)) this.#hide();
		else this.#popup?.place();
	}

	#leave(event: MouseEvent): void {
		const next = event.relatedTarget;
		const entersReport =
			this.#popup?.scrolls &&
			next instanceof Node &&
			(this.#popup.contains(next) || this.node.contains(next));
		if (!entersReport) this.#hide();
	}

	#readReport(event: KeyboardEvent): void {
		const modified =
			event.altKey || event.ctrlKey || event.metaKey || event.shiftKey;
		if (modified || document.activeElement !== this.node) return;
		if (!this.#popup?.scrolls) return;

		if (event.key === "PageDown") this.#popup.scrollPage(1);
		else if (event.key === "PageUp") this.#popup.scrollPage(-1);
		else if (event.key === "Escape") this.#hide();
		else return;

		event.preventDefault();
		event.stopPropagation();
	}
}

function scrolledOut(trigger: Element, pane: Element): boolean {
	const { overflowX, overflowY } = getComputedStyle(pane);
	if (overflowX === "visible" && overflowY === "visible") return false;

	const view = pane.getBoundingClientRect();
	const rect = trigger.getBoundingClientRect();
	return (
		rect.right <= view.left ||
		rect.left >= view.right ||
		rect.bottom <= view.top ||
		rect.top >= view.bottom
	);
}
