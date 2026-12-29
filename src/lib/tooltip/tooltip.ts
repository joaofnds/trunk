import type { Scheduler } from "../scheduler.js";
import { hidesText } from "../text-overrun.js";
import { TooltipPopup } from "./tooltip-popup.js";

export const SHOW_DELAY_MS = 300;

export class Tooltip {
	readonly #attending = new AbortController();
	readonly #textChanges = new MutationObserver(() => this.#refresh());
	readonly #removals = new MutationObserver(() => {
		if (!this.trigger.isConnected) this.end();
	});
	#popup: TooltipPopup | null = null;
	#pressed = false;
	readonly #pending: number;

	constructor(
		private readonly trigger: HTMLElement,
		private readonly scheduler: Scheduler,
		private readonly onend: () => void,
	) {
		const signal = this.#attending.signal;
		const end = () => this.end();
		trigger.addEventListener("mouseleave", (event) => this.#leave(event), {
			signal,
		});
		trigger.addEventListener("blur", end, { signal });
		trigger.addEventListener("mousedown", () => this.#press(), { signal });
		trigger.addEventListener("click", end, { signal });
		trigger.addEventListener("keydown", (event) => this.#readReport(event), {
			signal,
		});
		document.addEventListener("focusin", (event) => this.#yield(event), {
			signal,
		});

		this.#pending = scheduler.setTimeout(
			() => this.#show(),
			this.#shows === "at-once" ? 0 : SHOW_DELAY_MS,
		);
	}

	end(): void {
		this.scheduler.clearTimeout(this.#pending);
		this.#attending.abort();
		this.#textChanges.disconnect();
		this.#removals.disconnect();
		this.#removePopup();
		this.onend();
	}

	get #shows(): string | undefined {
		return this.trigger.dataset.tooltipShows;
	}

	#show(): void {
		if (!this.trigger.isConnected) {
			this.end();
			return;
		}

		window.addEventListener("resize", () => this.#refresh(), {
			signal: this.#attending.signal,
		});
		window.addEventListener("scroll", (event) => this.#followScroll(event), {
			capture: true,
			signal: this.#attending.signal,
		});
		this.#textChanges.observe(this.trigger, {
			attributeFilter: ["data-tooltip"],
		});
		this.#removals.observe(document.body, { childList: true, subtree: true });

		this.#refresh();
	}

	/** Attended to the end of the press, so that the focus a press brings and a
	 *  drag that starts with it show nothing. */
	#press(): void {
		this.#pressed = true;
		this.#refresh();
	}

	#refresh(): void {
		const text = this.trigger.dataset.tooltip ?? "";
		const fits = this.#shows === "when-cut" && !hidesText(this.trigger);
		if (this.#pressed || !text.trim() || fits) {
			this.#removePopup();
			return;
		}

		this.#popup ??= new TooltipPopup(this.scheduler, this.trigger, (event) =>
			this.#leave(event),
		);
		this.#popup.render(text);
	}

	#removePopup(): void {
		this.#popup?.remove();
		this.#popup = null;
	}

	#followScroll(event: Event): void {
		const pane = event.target;
		if (!(pane instanceof Node) || !pane.contains(this.trigger)) return;

		if (
			pane instanceof Element &&
			scrolledOut({ trigger: this.trigger, pane })
		) {
			this.end();
		} else {
			this.#popup?.place();
		}
	}

	/** A dialog a key opens covers the element while the pointer still rests on it. */
	#yield({ target }: FocusEvent): void {
		const dialog = target instanceof Element && target.closest("dialog");
		if (dialog && !dialog.contains(this.trigger)) this.end();
	}

	#leave(event: MouseEvent): void {
		const next = event.relatedTarget;
		const entersReport =
			this.#popup?.scrolls &&
			next instanceof Node &&
			(this.#popup.contains(next) || this.trigger.contains(next));
		if (!entersReport) this.end();
	}

	#readReport(event: KeyboardEvent): void {
		const modified =
			event.altKey || event.ctrlKey || event.metaKey || event.shiftKey;
		if (modified || document.activeElement !== this.trigger) return;

		if (!this.#popup?.scrolls) return;

		if (event.key === "PageDown") this.#popup.scrollPage(1);
		else if (event.key === "PageUp") this.#popup.scrollPage(-1);
		else if (event.key === "Escape") this.end();
		else return;

		event.preventDefault();
		event.stopPropagation();
	}
}

function scrolledOut({
	trigger,
	pane,
}: {
	readonly trigger: Element;
	readonly pane: Element;
}): boolean {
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
