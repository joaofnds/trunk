import type { Scheduler } from "./scheduler.js";
import { Tooltip } from "./tooltip.js";

/** Shows the text any element carries in `data-tooltip` beside it while it is
 *  pointed at or focused, one added later included, since the delay of the
 *  browser's own `title` cannot be shortened. An element's `aria-label` stays
 *  its accessible name. `data-tooltip-shows` changes when it shows: `at-once`
 *  as the pointer enters, for a mark that names nothing until it is pointed at,
 *  and `when-cut` only while the element cuts its own text. */
export function trackTooltips(scheduler: Scheduler): () => void {
	const tooltips = new Tooltips(scheduler);
	return () => tooltips.stop();
}

class Tooltips {
	readonly #listening = new AbortController();
	readonly #attended = new Map<HTMLElement, Tooltip>();

	constructor(private readonly scheduler: Scheduler) {
		const captured = { capture: true, signal: this.#listening.signal };
		const attend = (event: Event) => this.#attend(event.target);

		document.addEventListener("mouseenter", attend, captured);
		document.addEventListener("focus", attend, captured);
	}

	stop(): void {
		this.#listening.abort();
		for (const tooltip of this.#attended.values()) tooltip.end();
	}

	#attend(trigger: EventTarget | null): void {
		if (!(trigger instanceof HTMLElement)) return;

		if (trigger.dataset.tooltip === undefined) return;

		if (this.#attended.has(trigger)) return;

		const leave = () => this.#attended.delete(trigger);
		this.#attended.set(trigger, new Tooltip(trigger, this.scheduler, leave));
	}
}
