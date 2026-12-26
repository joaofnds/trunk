import type { Attachment } from "svelte/attachments";
import type { MergeRegion, MergeSides } from "../command-replies.js";
import { displayColumns, TAB_SIZE } from "../display-columns.js";
import { itemAt } from "../item-at.js";
import { measureRowMetrics, type RowMetrics } from "../row-metrics.js";
import {
	buildMergeSideRows,
	CONFLICT_HEADER_HEIGHT,
} from "./merge-side-rows.js";
import type { MergeSide } from "./taken-lines.js";
import { WrappedLines } from "./wrapped-lines.svelte.js";

interface MergeRowsView {
	sides(): MergeSides | undefined;
	conflicts(): readonly number[];
	contextLines(): number;
	wordWrap(): boolean;
	showInvisibles(): boolean;
}

const PLAIN = /^[^\t\u0080-\uFFFF]*$/;
const TABS = { tabSize: TAB_SIZE, invisibles: false };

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

	readonly wraps: boolean = $derived.by(
		() => this.view.wordWrap() && this.fixedPitch,
	);

	readonly columns: number = $derived.by(() => {
		const { ours, theirs } = this.#widths;
		const character = this.#metrics?.charWidthPx;
		if (!this.wraps || !character || ours <= 0 || theirs <= 0) return 0;

		return Math.max(1, Math.floor(Math.min(ours, theirs) / character));
	});

	readonly widest: number = $derived.by(() => {
		if (this.wraps) return 0;

		let widest = 0;
		for (const { oursLines, theirsLines } of this.#regions) {
			for (const lines of [oursLines, theirsLines]) {
				for (const line of lines) widest = Math.max(widest, columnsOf(line));
			}
		}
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

	readonly headerCentres: readonly number[] = $derived.by(() =>
		this.view
			.conflicts()
			.map(
				(region) =>
					itemAt(this.model.regionTops, region) + CONFLICT_HEADER_HEIGHT / 2,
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

	get unfolded(): ReadonlySet<number> {
		return this.#unfolded;
	}

	get fixedPitch(): boolean {
		return this.#metrics?.monospace ?? true;
	}

	toggleWholeFile(): void {
		this.#wholeFile = !this.#wholeFile;
	}

	unfold(region: number): void {
		this.#unfolded = new Set([...this.#unfolded, region]);
	}

	restore(folds: {
		readonly fullFile: boolean;
		readonly expanded: readonly number[];
	}): void {
		this.#wholeFile = folds.fullFile;
		this.#unfolded = new Set(folds.expanded);
	}

	readonly probe: Attachment<HTMLElement> = (element) => {
		this.#metrics = measureRowMetrics(element);
	};

	resize(side: MergeSide, width: number): void {
		this.#widths[side] = width;
	}

	textOf(side: MergeSide): (row: number) => string | undefined {
		return (row) => this.model.rows[row]?.[side]?.text.replace(/\r$/, "");
	}
}

function columnsOf(line: string): number {
	return PLAIN.test(line) ? line.length : displayColumns(line, TABS);
}
