import type { Scheduler } from "../scheduler.js";
import { PaneThumbs } from "./pane-thumbs.js";
import { PAN_EVENT, type Pan } from "./scroll-pan.js";

const IGNORED_RANGE_PX = 2;

/** `scroll` does not bubble but is captured, so this reaches a pane added later
 *  too. The native scrollbars are hidden rather than styled:
 *  `docs/architecture/scrollbars.md` says why. */
export function trackScrollActivity(scheduler: Scheduler): () => void {
	const activity = new ScrollActivity(scheduler);
	return () => activity.stop();
}

class ScrollActivity {
	readonly #panes = new Map<HTMLElement, PaneThumbs>();
	readonly #lastScrollLeft = new WeakMap<HTMLElement, number>();
	readonly #listening = new AbortController();

	constructor(private readonly scheduler: Scheduler) {
		const signal = this.#listening.signal;
		const captured = { capture: true, signal };
		const release = () => {
			for (const pane of this.#panes.values()) pane.release();
		};

		document.addEventListener(
			"scroll",
			(event) => this.#onScroll(event),
			captured,
		);
		document.addEventListener(
			PAN_EVENT,
			(event) => this.#onPan(event),
			captured,
		);
		window.addEventListener(
			"pointermove",
			(event) => {
				for (const pane of this.#panes.values()) pane.follow(event);
			},
			{ signal },
		);
		window.addEventListener("pointerup", release, { signal });
		window.addEventListener("pointercancel", release, { signal });
	}

	stop(): void {
		this.#listening.abort();
		for (const pane of this.#panes.values()) pane.remove();
		this.#panes.clear();
	}

	#onScroll(event: Event): void {
		const element = event.target;
		if (
			!(element instanceof HTMLElement) ||
			!isShown(element) ||
			!wantsThumb(element)
		) {
			return;
		}

		this.#panes.get(element)?.followPane();

		const movedSideways =
			element.scrollLeft !== (this.#lastScrollLeft.get(element) ?? 0);
		this.#lastScrollLeft.set(element, element.scrollLeft);

		const showsVertical =
			element.scrollHeight - element.clientHeight > IGNORED_RANGE_PX;
		const showsHorizontal =
			movedSideways &&
			element.scrollWidth - element.clientWidth > IGNORED_RANGE_PX &&
			scrollsSideways(element);
		if (!showsVertical && !showsHorizontal) return;

		const thumbs = this.#thumbsOf(element);
		if (showsVertical) thumbs.showVertical();
		if (showsHorizontal) thumbs.showHorizontal();
		thumbs.settle();
	}

	#onPan(event: CustomEvent<Pan>): void {
		const element = event.target;
		if (!(element instanceof HTMLElement) || !isShown(element)) return;

		const thumbs = this.#thumbsOf(element);
		thumbs.showPan(event.detail);
		thumbs.settle();
	}

	#thumbsOf(element: HTMLElement): PaneThumbs {
		const shown = this.#panes.get(element);
		if (shown) return shown;

		const thumbs = new PaneThumbs(element, this.scheduler, () =>
			this.#panes.delete(element),
		);
		this.#panes.set(element, thumbs);

		return thumbs;
	}
}

function scrollsSideways(element: HTMLElement): boolean {
	const overflowX = getComputedStyle(element).overflowX;
	return overflowX === "auto" || overflowX === "scroll";
}

/** A background tab stays laid out under the active one with only its
 *  visibility hidden, so its panes keep their rects and keep scrolling, and a
 *  body-level thumb would draw over the tab the user is looking at. */
function isShown(element: HTMLElement): boolean {
	return getComputedStyle(element).visibility === "visible";
}

function wantsThumb(element: HTMLElement): boolean {
	return element.dataset.scrollThumb !== "none";
}
