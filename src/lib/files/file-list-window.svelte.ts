import { untrack } from "svelte";
import type { Attachment } from "svelte/attachments";
import { ROW_HEIGHT } from "../chrome-heights.js";
import { type Band, distanceInto, rowsWithin } from "../uniform-rows.js";

/** Builds only the rows in sight and as much again either side, because a
 *  status change replaces the list and building a few thousand rows froze the
 *  panel. What is in sight is what every clipping box around the list leaves
 *  showing, since a commit's details scroll the pane the list sits in. */
export class FileListWindow {
	#list: HTMLElement | undefined;
	#clips: readonly HTMLElement[] = [];
	#top = $state(0);
	#height = $state(0);
	#scrolled = 0;
	#shownTo = $state(0);
	#rowsAfterFold = $state<number>();

	readonly shown = $derived.by(() =>
		rowsWithin(
			{
				top: this.#top - this.#height,
				bottom: this.#top + 2 * this.#height,
			},
			{ rowHeight: ROW_HEIGHT, count: this.rowCount() },
		),
	);

	constructor(private readonly rowCount: () => number) {}

	get heightAbove(): number {
		return this.shown.start * ROW_HEIGHT;
	}

	get heightBelow(): number {
		return this.#contentHeight - this.shown.end * ROW_HEIGHT;
	}

	/** Room for the rows, and for what the pane showed before there were fewer of
	 *  them. Without it the browser scrolls the pane back, which moves the control
	 *  that was pressed. */
	get #contentHeight(): number {
		const rows = this.rowCount();
		const holds = this.#top === 0 || this.#rowsAfterFold === rows;

		return Math.max(rows * ROW_HEIGHT, holds ? this.#shownTo : 0);
	}

	readonly hold: Attachment<HTMLElement> = (list) => {
		const measure = () => this.#measure();
		const clips = clipsAround(list);
		this.#list = list;
		this.#clips = clips;
		list.scrollTop = this.#scrolled;
		untrack(measure);

		const observer = new ResizeObserver(measure);
		for (const box of clips) {
			observer.observe(box);
			box.addEventListener("scroll", measure, { passive: true });
		}

		return () => {
			observer.disconnect();
			for (const box of clips) box.removeEventListener("scroll", measure);
		};
	};

	/** Keeps a row in sight that has just folded where it is. */
	holdFold(): void {
		this.#rowsAfterFold = this.rowCount();
	}

	reveal(row: number): void {
		const list = this.#list;
		if (!list || row < 0 || row >= this.rowCount()) return;

		const contentTop = list.getBoundingClientRect().top - list.scrollTop;
		const distance = distanceInto({
			open: openBand(this.#clips),
			row: {
				top: contentTop + row * ROW_HEIGHT,
				bottom: contentTop + (row + 1) * ROW_HEIGHT,
			},
		});
		if (distance === 0) return;

		const scroller =
			this.#clips.find((box) => box.scrollHeight > box.clientHeight) ?? list;
		scroller.scrollTop += distance;
		this.#measure();
	}

	#measure(): void {
		const list = this.#list;
		if (!list) return;

		const band = openBand(this.#clips);
		const listTop = list.getBoundingClientRect().top;
		this.#scrolled = list.scrollTop;
		this.#top = this.#scrolled + Math.max(0, band.top - listTop);
		this.#height = Math.max(0, band.bottom - band.top);
		// A pane pulled past its end shows more than there is, and would grow for as
		// long as it is pulled.
		this.#shownTo = Math.min(
			this.#scrolled + band.bottom - listTop,
			this.#contentHeight,
		);
	}
}

function clipsAround(list: HTMLElement): HTMLElement[] {
	const clips = [list];
	for (let box = list.parentElement; box; box = box.parentElement) {
		if (getComputedStyle(box).overflowY !== "visible") clips.push(box);
	}

	return clips;
}

function openBand(boxes: readonly HTMLElement[]): Band {
	const rects = boxes.map((box) => box.getBoundingClientRect());
	return {
		top: Math.max(...rects.map((rect) => rect.top)),
		bottom: Math.min(...rects.map((rect) => rect.bottom)),
	};
}
