import { tick } from "svelte";
import { announcePan, type Pan } from "../scroll/scroll-pan.js";
import { isSideways } from "../scroll/wheel.js";
import { textOverrun } from "../text-overrun.js";
import type { GraphColumns } from "./graph-columns.svelte.js";
import {
	COLUMN_PADDING_X,
	LANE_WIDTH,
	TABLE_INSET_X,
} from "./graph-constants.js";

/** A column whose content pans sideways inside it. */
interface ColumnPan extends Pan {
	/** Whether a pointer this far into the table is over the column. */
	holds(x: number): boolean;
	offset(): number;
	/** How far the content runs past the column. */
	range(): number;
}

function columnPan(column: {
	/** Where the column lies in the table, before any sideways scroll. */
	band(): { start: number; width: number };
	offset(): number;
	range(): number;
	scrollTo(offset: number): void;
}): ColumnPan {
	return {
		offset: column.offset,
		range: column.range,
		scrollTo: column.scrollTo,
		holds(x) {
			const { start, width } = column.band();
			return x >= start && x < start + width;
		},
		extent(viewport) {
			const { start, width } = column.band();
			const tableLeft =
				viewport.getBoundingClientRect().left +
				TABLE_INSET_X -
				viewport.scrollLeft;

			return {
				trackStart: tableLeft + start,
				trackLength: width,
				offset: column.offset(),
				scrollLength: width + column.range(),
				clientLength: width,
			};
		},
	};
}

/** The summaries the list shows now, of all the rows it has mounted. */
function summariesOnScreen(viewport: HTMLElement): HTMLElement[] {
	const { top, bottom } = viewport.getBoundingClientRect();
	const mounted = viewport.querySelectorAll<HTMLElement>(
		"[data-message-summary]",
	);

	return Array.from(mounted).filter((summary) => {
		const row = summary.getBoundingClientRect();
		return row.bottom > top && row.top < bottom;
	});
}

interface ColumnPansView {
	readonly columns: GraphColumns;
	readonly laneCount: () => number;
	/** The virtual list's scroller, or null while the list is not mounted. */
	readonly viewport: () => HTMLElement | null;
	/** Message's header cell: the engine lays out the column's width there. */
	readonly messageHeader: () => HTMLElement | null;
	/** Reads what decides which summaries the rows show, and how much of each. */
	readonly trackRows: () => void;
}

/** How far the Graph and Message columns are panned sideways inside themselves. */
export class ColumnPans {
	#graphOffset = $state(0);
	#messageOffset = $state(0);

	/** The width that draws every lane. */
	readonly lanesWidth = $derived.by(
		() => Math.max(this.view.laneCount(), 1) * LANE_WIDTH,
	);
	readonly #graphRange = $derived.by(() =>
		this.view.columns.visible.graph
			? Math.max(
					0,
					this.lanesWidth - this.view.columns.graphWidth + 2 * COLUMN_PADDING_X,
				)
			: 0,
	);
	readonly #pans: readonly ColumnPan[];

	constructor(private readonly view: ColumnPansView) {
		this.#pans = [this.#graphPan(), this.#messagePan()];

		$effect(() => {
			if (this.#graphOffset > this.#graphRange) {
				this.#graphOffset = this.#graphRange;
			}
		});
		$effect(() => {
			const viewport = this.view.viewport();
			if (!viewport) return;

			const clamp = () => this.#clampMessage();
			viewport.addEventListener("scroll", clamp);
			return () => viewport.removeEventListener("scroll", clamp);
		});
		$effect(() => {
			this.view.trackRows();
			void tick().then(() => this.#clampMessage());
		});
	}

	/** How much of the lanes is panned out past the Graph column's start. */
	get graphOffset(): number {
		return Math.min(this.#graphOffset, this.#graphRange);
	}

	get messageOffset(): number {
		return this.#messageOffset;
	}

	showGraphStart() {
		this.#graphOffset = 0;
	}

	/**
	 * A sideways gesture over a column that pans moves its content until that
	 * reaches its end in the gesture's direction, and from there, or anywhere
	 * else, it scrolls the table. While the table can scroll sideways the pan
	 * cancels the gesture, or the table would move under it too; a table that fits
	 * leaves the gesture to the engine. A wheel event that is not sideways is the
	 * engine's whole, since WebKit holds its own scrollers to the swipe's main axis.
	 */
	pan(event: WheelEvent & { currentTarget: HTMLElement }) {
		if (!isSideways(event)) return;

		const viewport = this.view.viewport();
		if (!viewport) return;

		const left = event.currentTarget.getBoundingClientRect().left;
		const pointerX = event.clientX - left - TABLE_INSET_X + viewport.scrollLeft;
		const column = this.#pans.find((pan) => pan.holds(pointerX));
		if (!column) return;

		const panned = Math.max(
			0,
			Math.min(column.range(), column.offset() + event.deltaX),
		);
		if (panned === column.offset()) return;

		if (viewport.scrollWidth > viewport.clientWidth) event.preventDefault();
		column.scrollTo(panned);
		announcePan(viewport, column);
	}

	#graphPan(): ColumnPan {
		const columns = this.view.columns;

		return columnPan({
			band: () => ({ start: columns.graphStart, width: columns.graphWidth }),
			offset: () => this.#graphOffset,
			range: () => this.#graphRange,
			scrollTo: (offset) => {
				this.#graphOffset = offset;
			},
		});
	}

	#messagePan(): ColumnPan {
		const { columns, messageHeader } = this.view;

		return columnPan({
			band: () => ({
				start: columns.graphStart + columns.graphWidth,
				width: messageHeader()?.getBoundingClientRect().width ?? 0,
			}),
			offset: () => this.#messageOffset,
			range: () => this.#messageOverrun(),
			scrollTo: (offset) => {
				this.#messageOffset = offset;
			},
		});
	}

	/** How far the longest cut summary on screen runs past what its row shows. */
	#messageOverrun(): number {
		const viewport = this.view.viewport();
		if (!viewport) return 0;

		return Math.ceil(
			Math.max(0, ...summariesOnScreen(viewport).map(textOverrun)),
		);
	}

	/** The pan's end is read from the summaries on screen, and a pan left past it
	 *  moves them out of their cells, so whatever changes those summaries pulls
	 *  the pan back to their end: a scroll, new rows, or a new width. */
	#clampMessage() {
		if (this.#messageOffset > 0) {
			this.#messageOffset = Math.min(
				this.#messageOffset,
				this.#messageOverrun(),
			);
		}
	}
}
