import { onMount } from "svelte";
import { windowFor } from "../virtual-window.js";
import type { DiffListHeights } from "./diff-list-heights.svelte.js";

interface ViewportView {
	rowCount(): number;
	/** Space after the last row, for what hangs below it. */
	trailingSpace(): number;
	/** Hears that the viewport grew or shrank. */
	onresize(): void;
}

/** The part of a diff's list on screen. Construct during component
 *  initialisation. */
export class DiffListViewport {
	element = $state<HTMLElement | null>(null);
	/** The element the rows are drawn in. */
	rows = $state<HTMLElement | null>(null);
	/** How far the list is scrolled sideways. */
	panLeft = $state(0);
	#top = $state(0);
	#height = $state(0);
	#revision = 0;
	#lastExtent = $state(0);
	/** How tall the list is, which stays what it was while a row waits to be
	 *  measured. */
	readonly contentHeight = $derived.by(() => {
		if (!this.heights.ready) return this.#lastExtent;

		const count = this.view.rowCount();
		return count > 0
			? this.heights.offsets[count] + this.view.trailingSpace()
			: 0;
	});
	/** The scroll position the rows are drawn for, held within the list while
	 *  the browser has yet to report one it clamped or overscrolled. */
	readonly renderedTop = $derived(
		Math.max(
			0,
			Math.min(this.#top, Math.max(0, this.contentHeight - this.#height)),
		),
	);
	/** The rows to draw: those on screen, and a screen more each way. */
	readonly shown = $derived.by(() =>
		windowFor(this.heights.offsets, {
			scrollTop: this.renderedTop,
			viewportHeight: this.#height,
			overscanPx: this.#height,
		}),
	);

	constructor(
		private readonly heights: DiffListHeights,
		private readonly view: ViewportView,
	) {
		$effect(() => {
			if (this.heights.ready) this.#lastExtent = this.contentHeight;
		});
		onMount(() => this.#followSize());
	}

	get top(): number {
		return this.#top;
	}

	get height(): number {
		return this.#height;
	}

	/** Counts the vertical scrolls, for a caller to tell whether one came. */
	get revision(): number {
		return this.#revision;
	}

	/** Index of the row at the top of the viewport. */
	topIndex(): number {
		return this.#indexAt(this.#top);
	}

	/** Index of the row at the top as the rows are drawn. */
	renderedTopIndex(): number {
		return this.#indexAt(this.renderedTop);
	}

	/** The first row the viewport shows from its top edge, which is the row
	 *  below the top one where the viewport cuts that one, unless the list ends
	 *  there. */
	firstWholeIndex(): number {
		const top = this.topIndex();
		const cut = this.heights.offsets[top] < this.#top;
		return cut && top + 1 < this.view.rowCount() ? top + 1 : top;
	}

	/** Where an element of the rows sits in the list. */
	placeOf(element: Element): number {
		return (
			element.getBoundingClientRect().top -
			(this.rows?.getBoundingClientRect().top ?? 0)
		);
	}

	scrollTo(top: number): void {
		if (!this.element) return;

		if (top !== this.element.scrollTop) this.element.scrollTop = top;
		this.record(this.element.scrollTop);
	}

	/** Scrolls the least distance that shows the list from `top` to `bottom`,
	 *  and not at all when it already shows. */
	reveal(top: number, bottom: number): void {
		if (!this.element) return;

		// WebKit may already have scrolled while the rows drawn still cover the
		// old place. Use the native position even when the row needs no scroll.
		this.record(this.element.scrollTop);
		if (top < this.#top) {
			this.scrollTo(top);
		} else if (bottom > this.#top + this.#height) {
			this.scrollTo(Math.min(top, bottom - this.#height));
		}
	}

	record(top: number): void {
		if (top === this.#top) return;

		this.#top = top;
		this.#revision++;
	}

	/** Takes in where the browser scrolled to. */
	follow(): void {
		this.record(this.element?.scrollTop ?? 0);
		this.panLeft = this.element?.scrollLeft ?? 0;
	}

	#indexAt(top: number): number {
		return windowFor(this.heights.offsets, {
			scrollTop: top,
			viewportHeight: this.#height,
			overscanPx: 0,
		}).start;
	}

	#followSize(): (() => void) | undefined {
		const element = this.element;
		if (!element) return undefined;

		const measure = () => {
			if (element.clientHeight === this.#height) return;

			this.#height = element.clientHeight;
			this.view.onresize();
		};
		measure();
		const observer = new ResizeObserver(measure);
		observer.observe(element);

		return () => observer.disconnect();
	}
}
