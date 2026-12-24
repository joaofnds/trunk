import type { Attachment } from "svelte/attachments";
import { ROW_HEIGHT } from "../chrome-heights.js";
import { type Band, distanceInto, rowsWithin } from "../uniform-rows.js";

/**
 * The part of a list of files that is in sight. Only the rows there, and as
 * much again either side, are built: a status change replaces the list, and
 * building every row of a few thousand changed files froze the panel for most
 * of a second. Spacers stand in for the rest, so the list is as tall as all its
 * rows and a section sized by its content sizes the same.
 *
 * What is in sight is whatever the list's own box and every box around it that
 * clips leave showing, since the staging panel scrolls the list itself while a
 * commit's details scroll the pane the list sits in.
 */
export class FileListWindow {
	#list: HTMLElement | undefined;
	#clips: readonly HTMLElement[] = [];
	#top = $state(0);
	#height = $state(0);

	/** The rows to build. */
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

	/** How tall the rows before the built ones are. */
	get heightAbove(): number {
		return this.shown.start * ROW_HEIGHT;
	}

	/** How tall the rows after the built ones are. */
	get heightBelow(): number {
		return (this.rowCount() - this.shown.end) * ROW_HEIGHT;
	}

	/** Follows what is in sight of the element that holds the rows. */
	readonly hold: Attachment<HTMLElement> = (list) => {
		const measure = () => this.#measure();
		const clips = clipsAround(list);
		this.#list = list;
		this.#clips = clips;
		measure();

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

	/** Scrolls the least distance that shows the whole row, and not at all when
	 *  it already shows, so the cursor never moves out of sight. The list scrolls
	 *  when it overflows, and otherwise the nearest box around it that does. */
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
		if (!this.#list) return;

		const band = openBand(this.#clips);
		const listTop = this.#list.getBoundingClientRect().top;
		this.#top = this.#list.scrollTop + Math.max(0, band.top - listTop);
		this.#height = Math.max(0, band.bottom - band.top);
	}
}

/** The list, then each ancestor that clips what overflows it. */
function clipsAround(list: HTMLElement): HTMLElement[] {
	const clips = [list];
	for (let box = list.parentElement; box; box = box.parentElement) {
		if (getComputedStyle(box).overflowY !== "visible") clips.push(box);
	}
	return clips;
}

/** What the clipping boxes leave open. */
function openBand(boxes: readonly HTMLElement[]): Band {
	const rects = boxes.map((box) => box.getBoundingClientRect());
	return {
		top: Math.max(...rects.map((rect) => rect.top)),
		bottom: Math.min(...rects.map((rect) => rect.bottom)),
	};
}
