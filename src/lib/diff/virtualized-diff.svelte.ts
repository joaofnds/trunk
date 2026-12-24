import { untrack } from "svelte";
import type { ThreadId } from "../command-replies.js";
import { measure } from "../perf.js";
import type { ComposerPlace } from "../review/composer-place.js";
import type { ThreadReadingPosition } from "../review/diff-thread-position.js";
import { getScheduler } from "../scheduler.js";
import type { ContentMode } from "../types.js";
import type { DiffListHandle } from "./diff-list-handle.js";
import type { DiffNav, StopPosition } from "./diff-nav.js";
import { rangeEdgeAt } from "./diff-ranges.js";
import {
	DiffReadingPlace,
	type ReadingAnchor,
} from "./diff-reading-place.svelte.js";
import type { RowGeometry } from "./diff-row-geometry.js";
import { rowHeights } from "./diff-row-heights.js";
import {
	type HunkLine,
	type ReadingLine,
	rowIndexForLine,
	rowIndexForThread,
	type ThreadStart,
} from "./diff-row-lookup.js";
import type { DiffRow, DiffRowModel, RangeEdge } from "./diff-rows.js";
import { DiffStepper } from "./diff-stepper.svelte.js";
import { lineEndTabStop } from "./line-end.js";
import { MeasuredPane } from "./measured-pane.svelte.js";

export interface VirtualizedDiffDeps {
	readonly model: () => DiffRowModel;
	readonly geometry: () => RowGeometry;
	readonly wordWrap: () => boolean;
	readonly composer: () => ComposerPlace | null;
	readonly list: () => DiffListHandle | null;
	readonly startAt: () => ReadingAnchor | null;
	readonly content: () => ContentMode;
}

/** What every layout of a diff draws its rows with: their heights and widths in
 *  the pane, where the reader is in them, and the jumps between them. Construct
 *  during component initialisation. */
export class VirtualizedDiff implements DiffNav {
	readonly pane = new MeasuredPane((update) => this.#resizeRows(update));
	readonly #model = $derived.by(() => this.deps.model());
	readonly #geometry = $derived.by(() => this.deps.geometry());
	/** A proportional font makes column arithmetic meaningless, so wrapping is
	 *  refused rather than rendered at a height nothing can derive. */
	readonly wrapActive: boolean = $derived.by(
		() => this.deps.wordWrap() && (this.pane.metrics?.monospace ?? false),
	);
	readonly availableColumns: number = $derived.by(() => {
		const { metrics, widthPx } = this.pane;
		return metrics ? this.#geometry.availableColumns(widthPx, metrics) : 0;
	});
	readonly ready: boolean = $derived(
		this.pane.metrics !== null &&
			this.pane.widthPx > 0 &&
			(!this.wrapActive || this.availableColumns > 0),
	);
	readonly heights: (number | string)[] = $derived.by(() => this.#heights());
	/** A wrapped diff never pans. */
	readonly contentWidth: string = $derived.by(() => {
		const { metrics } = this.pane;
		return this.wrapActive || !metrics
			? "100%"
			: this.#geometry.contentWidth(metrics);
	});
	/** The tab stop a line's break mark reaches, past the widest line. */
	readonly codeTabStop: number = $derived(
		lineEndTabStop(Math.max(0, ...this.#model.columns)),
	);
	readonly gutterW: string = $derived(`${this.#model.gutterChars}ch`);
	readonly markerW: string = $derived(`${this.#model.markerChars}ch`);
	/** The blame column's width, in pixels since it draws in the app's font. */
	readonly blameW: string = $derived.by(() => {
		const { metrics } = this.pane;
		return `${metrics ? this.#geometry.blameWidthPx(metrics) : 0}px`;
	});
	/** Where the open composer was last scrolled to. It names the place rather
	 *  than holding the object, which is rebuilt whenever its owner re-derives, so
	 *  a reader who scrolled away from an open composer is not pulled back. */
	#revealedComposer: string | null = null;
	readonly #reading: DiffReadingPlace;
	readonly #stepper: DiffStepper;

	constructor(private readonly deps: VirtualizedDiffDeps) {
		$effect(() => this.#revealComposer());
		this.#reading = new DiffReadingPlace({
			...deps,
			wraps: () => this.wrapActive,
		});
		this.#stepper = new DiffStepper(deps, getScheduler());
	}

	searchRows(): readonly DiffRow[] {
		return this.#model.rows;
	}

	revealSearchRow(
		index: number,
		onrevealed?: (mark: HTMLElement) => void,
	): void {
		this.deps.list()?.revealSearchRow(index, onrevealed);
	}

	isReady(): boolean {
		return this.ready && (this.deps.list()?.isReady() ?? false);
	}

	readingLine(): ReadingLine | null {
		return this.#reading.line;
	}

	readingThread(): ThreadReadingPosition | null {
		return this.deps.list()?.readingThread() ?? null;
	}

	ordinalOf(path: string, hunkIndex: number): number {
		return this.#model.hunkNav.findIndex(
			(entry) => entry.path === path && entry.hunkIndex === hunkIndex,
		);
	}

	scrollToHunk(ordinal: number): void {
		const nav = this.#model.hunkNav[ordinal];
		if (!nav) return;

		this.deps.list()?.scrollToIndex(nav.rowIndex);
		this.#stepper.flashHeader(ordinal);
	}

	scrollToLine(line: HunkLine): void {
		const ordinal = this.ordinalOf(line.path, line.hunkIndex);
		const rowIndex = rowIndexForLine(this.#model, line);
		if (rowIndex < 0) {
			this.scrollToHunk(ordinal);
			return;
		}

		this.deps.list()?.scrollToIndex(rowIndex);
		this.#stepper.flashHeader(ordinal);
	}

	scrollToThread(start: ThreadStart): boolean {
		const rowIndex = rowIndexForThread(this.#model, start);
		if (rowIndex < 0) return false;

		this.deps.list()?.scrollToIndex(rowIndex);
		return true;
	}

	scrollToRangeThread(threadId: ThreadId): boolean {
		const list = this.deps.list();
		const range = this.#model.rangeAttachments.get(threadId);
		if (!list || !range) return false;

		list.scrollToIndex(range.startRow);
		return true;
	}

	position(): StopPosition | null {
		return this.#stepper.position;
	}

	step(direction: 1 | -1): void {
		this.#stepper.step(direction);
	}

	/** Whether row `index` is lit by the flash of the last jump. */
	flashLit(index: number): boolean {
		return this.#stepper.lit(index);
	}

	rangeEdgeAt(
		index: number,
		activeThreadId: string | null,
	): RangeEdge | undefined {
		return rangeEdgeAt(this.#model, index, activeThreadId);
	}

	#heights(): (number | string)[] {
		const { metrics } = this.pane;
		if (!this.ready || !metrics) return [];

		return measure("diff.rowHeights", (observation) => {
			observation.attr("rows", this.#model.rows.length);
			observation.attr("wrap", String(this.wrapActive));

			return rowHeights(this.#model, {
				metrics,
				availableColumns: this.availableColumns,
				wrap: this.wrapActive,
			});
		});
	}

	/** Changes something the wrapped rows take their heights from, and holds the
	 *  reader's place while the rows change under them. */
	#resizeRows(update: () => void): void {
		const list = this.deps.list();
		if (this.wrapActive && list) list.preservePosition(update);
		else update();
	}

	#revealComposer(): void {
		const place = this.deps.composer();
		const list = this.deps.list();
		if (!place) {
			this.#revealedComposer = null;
			return;
		}

		if (!list?.isReady()) return;

		const key = `${place.path}:${place.side}:${place.endLine}:${place.wholeFile}`;
		if (key === this.#revealedComposer) return;

		this.#revealedComposer = key;
		const index = untrack(() =>
			this.#model.rows.findIndex((row) => row.kind === "composer"),
		);
		if (index >= 0) list.revealIndex(index);
	}
}
