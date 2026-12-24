import { availableCharsFor, type RowMetrics } from "../row-metrics.js";
import type { DiffRowModel } from "./diff-rows.js";

// Horizontal room an inline row spends on something other than columns: 8px
// padding each side, the 3px change-indicator border, and the 8px gap after
// each of the two gutters. Erring high shortens the wrap point, which
// over-predicts a wrapped row's height, the safe direction.
const INLINE_CHROME_PX = 35;
// The gap after one gutter, which a row with a single number column spends once.
const GUTTER_GAP_PX = 8;

// Horizontal room one half spends on something other than columns: 8px padding
// each side, the 3px change-indicator border, the 8px gap after this half's one
// gutter, and the 1px divider between the halves.
const SPLIT_CHROME_PX = 28;

// The blame column's width in the diff row's columns, so it fits a short name
// and how long ago it changed the line.
const INLINE_BLAME_CHARS = 24;

// The width of the split layout's blame column, between the halves: an author's
// disc and how long ago they changed the line, or two discs side by side.
const SPLIT_BLAME_PX = 64;

type RowColumns = Pick<DiffRowModel, "columns" | "gutterChars" | "markerChars">;

/** How a layout's rows spend the width of their pane. Every width is computed,
 *  never measured: a virtual list never has the widest row mounted, so measuring
 *  one would make the extent jump while scrolling. */
export interface RowGeometry {
	/** The columns of code a line holds before it wraps. */
	availableColumns(paneWidthPx: number, metrics: RowMetrics): number;
	/** The CSS width of the rows when no line wraps. In pixels rather than `ch`,
	 *  because the content sits outside the rows and would resolve `ch` against
	 *  the app font instead of the diff row's. */
	contentWidth(metrics: RowMetrics): string;
	blameWidthPx(metrics: RowMetrics): number;
}

export interface InlineColumns {
	/** Two for a change, the old number and the new, and one for a file shown
	 *  whole, whose numbers agree. */
	readonly numberColumns: 1 | 2;
	readonly blameColumn: boolean;
}

export class InlineRowGeometry implements RowGeometry {
	readonly #widestChars: number;
	readonly #gutterChars: number;
	readonly #chromePx: number;
	readonly #blameChars: number;

	constructor(
		{ columns, gutterChars, markerChars }: RowColumns,
		{ numberColumns, blameColumn }: InlineColumns,
	) {
		this.#widestChars = columns[0] ?? 0;
		this.#blameChars = blameColumn ? INLINE_BLAME_CHARS : 0;
		this.#gutterChars =
			numberColumns * gutterChars + markerChars + this.#blameChars;
		this.#chromePx = INLINE_CHROME_PX - (2 - numberColumns) * GUTTER_GAP_PX;
	}

	availableColumns(paneWidthPx: number, metrics: RowMetrics): number {
		return availableCharsFor(
			paneWidthPx,
			this.#gutterChars,
			this.#chromePx,
			metrics,
		);
	}

	contentWidth({ charWidthPx }: RowMetrics): string {
		const chars = this.#gutterChars + this.#widestChars;

		return `${chars * charWidthPx + this.#chromePx}px`;
	}

	blameWidthPx({ charWidthPx }: RowMetrics): number {
		return this.#blameChars * charWidthPx;
	}
}

export class SplitRowGeometry implements RowGeometry {
	readonly #columns: readonly number[];
	readonly #gutterChars: number;
	readonly #blamePx: number;

	constructor(
		{ columns, gutterChars, markerChars }: RowColumns,
		blameColumn: boolean,
	) {
		this.#columns = columns;
		this.#gutterChars = gutterChars + markerChars;
		this.#blamePx = blameColumn ? SPLIT_BLAME_PX : 0;
	}

	/** What a single side has to wrap into. */
	availableColumns(paneWidthPx: number, metrics: RowMetrics): number {
		return availableCharsFor(
			(paneWidthPx - this.#blamePx) / 2,
			this.#gutterChars,
			SPLIT_CHROME_PX,
			metrics,
		);
	}

	/** The widest side plus what of the pane one half leaves, so the pan reaches
	 *  that side's last character. */
	contentWidth(metrics: RowMetrics): string {
		const widest = Math.max(this.maxLeftPx(metrics), this.maxRightPx(metrics));

		return `calc(${widest + this.#blamePx / 2}px + 50cqi)`;
	}

	blameWidthPx(): number {
		return this.#blamePx;
	}

	/** How far the old side pans. */
	maxLeftPx(metrics: RowMetrics): number {
		return this.#sideWidthPx(0, metrics);
	}

	/** How far the new side pans. */
	maxRightPx(metrics: RowMetrics): number {
		return this.#sideWidthPx(1, metrics);
	}

	/** The gutter counts, because it is pinned outside what pans: a ceiling of
	 *  text columns alone would stop short of the widest line's end. */
	#sideWidthPx(side: 0 | 1, { charWidthPx }: RowMetrics): number {
		const chars = this.#gutterChars + (this.#columns[side] ?? 0);

		return chars * charWidthPx + SPLIT_CHROME_PX;
	}
}
