import type { Attachment } from "svelte/attachments";
import type { MergeRegion, MergeSides } from "../command-replies.js";
import { measureRowMetrics, type RowMetrics } from "../diff/row-metrics.js";
import { displayColumns } from "../display-columns.js";
import {
	buildMergeSideRows,
	CONFLICT_HEADER_HEIGHT,
	type MergeSide,
} from "./merge-side-rows.js";
import { WrappedLines } from "./wrapped-lines.svelte.js";

interface MergeRowsView {
	/** The file on show, whose rows start folded and unmeasured again when it
	 *  changes. */
	sides(): MergeSides | undefined;
	/** The index of each conflict among the file's regions. */
	conflicts(): readonly number[];
	/** How many lines around a conflict stay when the rest is folded. */
	contextLines(): number;
	wordWrap(): boolean;
	showInvisibles(): boolean;
}

const PLAIN = /^[^\t\u0080-\uFFFF]*$/;

/** The rows the two sides of a merge draw, each as tall on one side as on the
 *  other: what is folded away, where lines wrap and how tall that makes them.
 *  Construct during component initialisation. */
export class MergeRows {
	#wholeFile = $state(true);
	#unfolded = $derived.by<ReadonlySet<number>>(() => {
		void this.#wholeFile;
		void this.#regions;
		return new Set();
	});
	#metrics = $state.raw<RowMetrics>();
	readonly #widths = $state<Record<MergeSide, number>>({ ours: 0, theirs: 0 });
	readonly wrapped: WrappedLines;

	readonly #regions: readonly MergeRegion[] = $derived.by(
		() => this.view.sides()?.regions ?? [],
	);

	/** Whether lines wrap, which needs a font whose characters are all as
	 *  wide. */
	readonly wraps: boolean = $derived.by(
		() => this.view.wordWrap() && this.fixedPitch,
	);

	/** How many columns both sides wrap at, or 0 while lines do not wrap. */
	readonly columns: number = $derived.by(() => {
		const { ours, theirs } = this.#widths;
		const character = this.#metrics?.charWidthPx;
		if (!this.wraps || !character || ours <= 0 || theirs <= 0) return 0;

		return Math.max(1, Math.floor(Math.min(ours, theirs) / character));
	});

	/** The widest line's columns, or 0 while lines wrap. Both sides pan as far
	 *  as either needs. */
	readonly widest: number = $derived.by(() => {
		if (this.wraps) return 0;

		let widest = 0;
		for (const { oursLines, theirsLines } of this.#regions)
			for (const lines of [oursLines, theirsLines])
				for (const line of lines) widest = Math.max(widest, columnsOf(line));
		return widest;
	});

	readonly model = $derived.by(() =>
		buildMergeSideRows(this.#regions, {
			context: this.#wholeFile ? null : this.view.contextLines(),
			expanded: this.#unfolded,
			wrapColumns: this.columns,
			measured: this.wrapped.heights,
			conflictPartners: this.view.sides()?.conflict_partners,
		}),
	);

	/** The middle of each conflict's header from the top of the rows. */
	readonly headerCentres: readonly number[] = $derived.by(() =>
		this.view
			.conflicts()
			.map(
				(region) => this.model.regionTops[region] + CONFLICT_HEADER_HEIGHT / 2,
			),
	);

	/** Another object whenever the rows were laid out anew as a whole, where
	 *  unfolding one gap only adds rows to the layout there is. */
	readonly layout: object = $derived.by(() => ({
		wholeFile: this.#wholeFile,
		columns: this.columns,
		measurement: this.wrapped.measurement,
	}));

	constructor(private readonly view: MergeRowsView) {
		this.wrapped = new WrappedLines({
			columns: () => this.columns,
			readLayout: () => {
				void this.#regions;
				void this.#widths.ours;
				void this.#widths.theirs;
				void this.columns;
				view.showInvisibles();
			},
		});
	}

	get wholeFile(): boolean {
		return this.#wholeFile;
	}

	/** The gaps unfolded one at a time, by their regions. */
	get unfolded(): ReadonlySet<number> {
		return this.#unfolded;
	}

	/** Whether the font's characters are all as wide, as far as is known. */
	get fixedPitch(): boolean {
		return this.#metrics?.monospace ?? true;
	}

	toggleWholeFile(): void {
		this.#wholeFile = !this.#wholeFile;
	}

	unfold(region: number): void {
		this.#unfolded = new Set([...this.#unfolded, region]);
	}

	/** Folds the file as the reader left it. */
	restore(folds: {
		readonly fullFile: boolean;
		readonly expanded: readonly number[];
	}): void {
		this.#wholeFile = folds.fullFile;
		this.#unfolded = new Set(folds.expanded);
	}

	/** Reads the font from an element that carries a row's styles. */
	readonly probe: Attachment<HTMLElement> = (element) => {
		this.#metrics = measureRowMetrics(element);
	};

	/** Hears how wide the code of a side is. */
	resize(side: MergeSide, width: number): void {
		this.#widths[side] = width;
	}

	/** A side's text at a row, as copy reads it. */
	textOf(side: MergeSide): (row: number) => string | undefined {
		return (row) => this.model.rows[row]?.[side]?.text.replace(/\r$/, "");
	}
}

function columnsOf(line: string): number {
	return PLAIN.test(line) ? line.length : displayColumns(line, 4, false);
}
