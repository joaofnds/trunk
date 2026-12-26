import type { Scheduler } from "../scheduler.js";
import { Tooltip } from "./tooltip.js";

/** Shows the text any element carries in `data-tooltip` beside it while it is
 *  pointed at or focused, one added later included, save that a field typed
 *  into takes the focus with no tooltip over its text, since the delay of the
 *  browser's own `title` cannot be shortened. An element's `aria-label` stays
 *  its accessible name. `data-tooltip-shows` changes when it shows: `at-once`
 *  as the pointer enters, for a mark that names nothing until it is pointed at,
 *  and `when-cut` only while the element cuts its own text. */
export function trackTooltips(scheduler: Scheduler): () => void {
	const tooltips = new Tooltips(scheduler);
	return () => tooltips.stop();
}

const carriesText = (target: EventTarget | null): target is HTMLElement =>
	target instanceof HTMLElement && target.dataset.tooltip !== undefined;

const isField = (target: HTMLElement): boolean =>
	target.matches("input, textarea");

function textAround(target: EventTarget | null): HTMLElement | null {
	if (!(target instanceof Element)) return null;

	const around = target.closest("[data-tooltip]");
	return carriesText(around) ? around : null;
}

class Tooltips {
	readonly #listening = new AbortController();
	readonly #attended = new Map<HTMLElement, Tooltip>();

	constructor(private readonly scheduler: Scheduler) {
		const captured = { capture: true, signal: this.#listening.signal };
		document.addEventListener("mouseover", (e) => this.#point(e), captured);
		document.addEventListener(
			"focus",
			({ target }) => {
				if (carriesText(target) && !isField(target)) this.#attend(target);
			},
			captured,
		);
	}

	stop(): void {
		this.#listening.abort();
		for (const tooltip of this.#attended.values()) tooltip.end();
	}

	/** The pointer reads the innermost text under it. Crossing between parts of
	 *  one element is no new visit, so a click's hiding holds until it leaves. */
	#point({ target, relatedTarget }: MouseEvent): void {
		const entered = textAround(target);
		if (entered !== null && entered !== textAround(relatedTarget)) {
			this.#attend(entered);
		}
	}

	#attend(trigger: HTMLElement): void {
		if (this.#attended.has(trigger)) return;

		for (const [outer, tooltip] of this.#attended) {
			if (outer.contains(trigger)) tooltip.end();
		}

		const leave = () => this.#attended.delete(trigger);
		this.#attended.set(trigger, new Tooltip(trigger, this.scheduler, leave));
	}
}
