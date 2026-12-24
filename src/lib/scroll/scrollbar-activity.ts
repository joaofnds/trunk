import type { Scheduler } from "../scheduler.js";
import { PaneThumbs } from "./pane-thumbs.js";
import { PAN_EVENT, type Pan } from "./scroll-pan.js";

const IGNORED_RANGE_PX = 2;

/** Paints a thumb over any pane while it scrolls, one added later included,
 *  since `scroll` does not bubble but is captured. The native scrollbars are
 *  hidden rather than styled: `docs/architecture/scrollbars.md` says why. */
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

		document.addEventListener("scroll", (e) => this.#onScroll(e), captured);
		document.addEventListener(PAN_EVENT, (e) => this.#onPan(e), captured);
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
		const el = event.target;
		if (!(el instanceof HTMLElement) || !isShown(el) || !wantsThumb(el)) return;

		this.#panes.get(el)?.followPane();

		// A pane with some incidental sideways overflow shows no sideways thumb
		// while it scrolls up and down; only a sideways scroll brings one.
		const movedSideways = el.scrollLeft !== (this.#lastScrollLeft.get(el) ?? 0);
		this.#lastScrollLeft.set(el, el.scrollLeft);

		const showsVertical = el.scrollHeight - el.clientHeight > IGNORED_RANGE_PX;
		const showsHorizontal =
			movedSideways &&
			el.scrollWidth - el.clientWidth > IGNORED_RANGE_PX &&
			scrollsSideways(el);
		if (!showsVertical && !showsHorizontal) return;

		const thumbs = this.#thumbsOf(el);
		if (showsVertical) thumbs.showVertical();
		if (showsHorizontal) thumbs.showHorizontal();
		thumbs.settle();
	}

	#onPan(event: CustomEvent<Pan>): void {
		const el = event.target;
		if (!(el instanceof HTMLElement) || !isShown(el)) return;

		const thumbs = this.#thumbsOf(el);
		thumbs.showPan(event.detail);
		thumbs.settle();
	}

	#thumbsOf(el: HTMLElement): PaneThumbs {
		const shown = this.#panes.get(el);
		if (shown) return shown;

		const thumbs = new PaneThumbs(el, this.scheduler, () =>
			this.#panes.delete(el),
		);
		this.#panes.set(el, thumbs);
		return thumbs;
	}
}

/** Whether the user can scroll this pane sideways, rather than only a script. */
function scrollsSideways(el: HTMLElement): boolean {
	const overflowX = getComputedStyle(el).overflowX;
	return overflowX === "auto" || overflowX === "scroll";
}

/** Whether the user can see this pane. A background tab stays laid out under
 *  the active one with only its visibility hidden, so its panes keep their
 *  rects and keep scrolling, and a body-level thumb would draw over the tab
 *  the user is looking at. */
function isShown(el: HTMLElement): boolean {
	return getComputedStyle(el).visibility === "visible";
}

/** Whether this scroller takes a thumb. One whose overflow something else
 *  shows, as the tab strip's fades do, sets `data-scroll-thumb="none"`. */
function wantsThumb(el: HTMLElement): boolean {
	return el.dataset.scrollThumb !== "none";
}
