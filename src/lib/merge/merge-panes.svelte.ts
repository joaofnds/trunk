import { onDestroy, tick, untrack } from "svelte";
import type { Attachment } from "svelte/attachments";
import type { MergeSides } from "../command-replies.js";
import type { Scheduler } from "../scheduler.js";
import { createHorizontalScrollSync } from "../scroll/scroll-sync.js";
import { windowFor } from "../virtual-window.js";
import { MERGE_LINE_HEIGHT } from "./merge-line-height.js";
import type { MergePosition } from "./merge-picks.js";
import type { MergeResolution } from "./merge-resolution.svelte.js";
import type { MergeRows } from "./merge-rows.svelte.js";
import { conflictNearest } from "./merge-scroll.js";
import { mergeScrollLayouts } from "./merge-scroll-layouts.js";
import { reflowedSideTop } from "./merge-side-reflow.js";
import type { MergeSideRow } from "./merge-side-rows.js";
import type { MergeSide } from "./taken-lines.js";

interface MergePanesView {
	readonly rows: MergeRows;
	readonly resolution: MergeResolution;
	sides(): MergeSides | undefined;
}

type Pane = MergeSide | "output";

const PANES: readonly Pane[] = ["ours", "theirs", "output"];
const OVERSCAN = 20 * MERGE_LINE_HEIGHT;

/** The two sides and the output, which scroll as one so the same lines stay
 *  beside each other, and the conflict the reader is at in them. Construct
 *  during component initialisation. */
export class MergePanes {
	readonly #elements = $state<Record<Pane, HTMLElement | undefined>>({
		ours: undefined,
		theirs: undefined,
		output: undefined,
	});
	#top = $state(0);
	#height = $state(400);
	#outputColumns = $state(0);
	#conflict = $state(0);
	#reading: MergeSide = "ours";
	#settling = false;
	#frame = 0;

	readonly pan = createHorizontalScrollSync();

	readonly visible = $derived.by(() =>
		windowFor(this.view.rows.model.offsets, {
			scrollTop: this.#top,
			viewportHeight: this.#height,
			overscanPx: OVERSCAN,
		}),
	);

	readonly #outputMaps = $derived.by(() =>
		mergeScrollLayouts(
			this.view.rows.model,
			this.view.sides()?.regions ?? [],
			this.#outputColumns,
		),
	);

	/** Which output lines match which of the sides', or null once the output is
	 *  typed and matches neither. */
	readonly #outputMap = $derived.by(() => {
		return this.view.resolution.typed
			? null
			: this.#outputMaps(this.view.resolution.taken);
	});

	constructor(
		private readonly scheduler: Scheduler,
		private readonly view: MergePanesView,
	) {
		this.#holdPlaceWhenRowsChange();
		this.#realignOutputWhenTakesChange();
		onDestroy(() => this.scheduler.cancelFrame(this.#frame));
	}

	get conflict(): number {
		return this.#conflict;
	}

	get region(): number | undefined {
		return this.view.resolution.conflicts[this.#conflict];
	}

	get hasPrevious(): boolean {
		return this.#conflict > 0;
	}

	get hasNext(): boolean {
		return this.#conflict < this.view.resolution.conflicts.length - 1;
	}

	get output(): HTMLElement | undefined {
		return this.#elements.output;
	}

	get outputColumns(): number {
		return this.#outputColumns;
	}

	placeOutput(element: HTMLElement | undefined): void {
		this.#elements.output = element;
	}

	hold(side: MergeSide): Attachment<HTMLElement> {
		return (element) => {
			this.#elements[side] = element;
			return () => {
				this.#elements[side] = undefined;
			};
		};
	}

	resize(height: number): void {
		this.#height = height;
	}

	wrapOutput(columns: number): void {
		this.#outputColumns = columns;
	}

	follow(pane: Pane): void {
		const element = this.#elements[pane];
		if (this.#settling || !element) return;

		const top = this.#sideTop(pane, element.scrollTop);
		if (top === null) return;

		this.#settling = true;
		this.#scrollPanes(top, pane);
		// Changing which rows are mounted during the scroll jitters the pane the
		// reader is moving, so that waits for the next frame.
		this.scheduler.cancelFrame(this.#frame);
		this.#frame = this.scheduler.requestFrame(() => {
			this.#top = this.#elements.ours?.scrollTop ?? top;
			this.#settleOnConflict();
			this.#settling = false;
		});
	}

	previous(): void {
		if (this.hasPrevious) this.#goTo(this.#conflict - 1);
	}

	next(): void {
		if (this.hasNext) this.#goTo(this.#conflict + 1);
	}

	step(direction: 1 | -1): void {
		const from = document.activeElement;
		const side = this.#elements.theirs?.contains(from) ? "theirs" : "ours";
		const fromLine = Boolean(from?.closest("[data-gutter-grip]"));
		if (direction === 1) this.next();
		else this.previous();

		const region = this.region;
		tick().then(() => {
			const pane = this.#elements[side];
			const line = fromLine
				? pane?.querySelector<HTMLElement>(
						`[data-conflict="${region}"] [data-gutter-grip]`,
					)
				: null;
			const header = pane?.querySelector<HTMLElement>(
				`[data-conflict-header="${region}"]`,
			);
			(line ?? header)?.focus({ preventScroll: true });
		});
	}

	unfold(row: MergeSideRow, side: MergeSide, control: HTMLElement): void {
		const focused = document.activeElement === control;
		this.#reading = side;
		this.view.rows.unfold(row.regionIdx);
		if (!focused) return;

		tick().then(() => {
			const pane = this.#elements[side];
			const first = pane?.querySelector<HTMLElement>(
				`[data-context="${row.regionIdx}-${row.slot}"]`,
			);
			(first ?? pane)?.focus({ preventScroll: true });
		});
	}

	position(): MergePosition | null {
		const { ours, output } = this.#elements;
		if (!(output instanceof HTMLTextAreaElement)) return null;

		return {
			conflict: this.#conflict,
			fullFile: this.view.rows.wholeFile,
			expanded: Array.from(this.view.rows.unfolded),
			sourceTop: ours?.scrollTop ?? 0,
			sourceLeft: ours?.scrollLeft ?? 0,
			outputTop: output.scrollTop,
			outputLeft: output.scrollLeft,
			start: output.selectionStart,
			end: output.selectionEnd,
			direction: output.selectionDirection,
		};
	}

	open(position: MergePosition | undefined): void {
		if (position) this.view.rows.restore(position);
		this.#conflict = position?.conflict ?? 0;
		this.#top = position?.sourceTop ?? 0;

		const opened = this.view.sides();
		tick().then(() => {
			if (opened === this.view.sides()) this.#restore(position);
		});
	}

	#restore(position: MergePosition | undefined): void {
		for (const side of [this.#elements.ours, this.#elements.theirs]) {
			if (side) side.scrollLeft = position?.sourceLeft ?? 0;
		}
		if (!position) {
			this.#goTo(0);
			return;
		}

		this.#scrollHere(position.sourceTop);
		const output = this.#elements.output;
		if (!(output instanceof HTMLTextAreaElement)) return;

		output.setSelectionRange(position.start, position.end, position.direction);
		output.scrollTop = position.outputTop;
		output.scrollLeft = position.outputLeft;
	}

	#goTo(conflict: number): void {
		this.#conflict = conflict;
		const centre = this.view.rows.headerCentres[conflict] ?? 0;
		const top = Math.max(0, centre - this.#height / 2);

		this.#scrollHere(top);
		this.#top = this.#elements.ours?.scrollTop ?? top;
	}

	/** Where the sides belong when a pane is at an offset, or null when they
	 *  stay where they are. */
	#sideTop(pane: Pane, offset: number): number | null {
		if (pane === "output") return this.#outputMap?.toSide(offset) ?? null;

		if (offset === this.#top) return null;

		this.#reading = pane;
		return offset;
	}

	#settleOnConflict(): void {
		if (this.view.resolution.conflicts.length === 0) return;

		this.#conflict = conflictNearest(
			this.view.rows.headerCentres,
			this.#top + this.#height / 2,
		);
	}

	#scrollHere(top: number): void {
		this.scheduler.cancelFrame(this.#frame);
		this.#ignoreOwnScroll();
		this.#scrollPanes(top);
	}

	#scrollPanes(top: number, except?: Pane): void {
		for (const pane of PANES) {
			const element = this.#elements[pane];
			if (!element || pane === except) continue;

			if (pane !== "output") {
				element.scrollTop = top;
			} else if (this.#outputMap) {
				element.scrollTop = this.#outputMap.toOutput(this.#reading, top);
			}
		}
	}

	#ignoreOwnScroll(): void {
		this.#settling = true;
		this.scheduler.requestFrame(() => {
			this.#settling = false;
		});
	}

	#holdPlaceWhenRowsChange(): void {
		const rows = this.view.rows;
		const read = () => ({
			model: rows.model,
			layout: rows.layout,
			sides: this.view.sides(),
		});
		let shown: ReturnType<typeof read> | undefined;

		// Before the page changes, since the browser clamps the old offset to
		// the new height.
		$effect.pre(() => {
			const before = shown;
			const after = read();
			shown = after;
			if (!before?.model.rows.length || before.sides !== after.sides) return;

			untrack(() => {
				const ours = this.#elements.ours;
				if (!ours) return;

				const top = reflowedSideTop({
					before: before.model,
					after: after.model,
					top: ours.scrollTop,
					viewport: this.#height,
					focusedRegion:
						before.layout === after.layout ? undefined : this.region,
					readingSide: this.#reading,
				});
				this.scheduler.cancelFrame(this.#frame);
				this.#ignoreOwnScroll();
				this.#top = top;
				tick().then(() => {
					if (shown !== after) return;

					ours.scrollTop = top;
					this.#scrollPanes(ours.scrollTop);
					this.#top = ours.scrollTop;
				});
			});
		});
	}

	#realignOutputWhenTakesChange(): void {
		$effect(() => {
			const { ours, output } = this.#elements;
			if (!this.#outputMap || !ours || !output) return;

			this.#ignoreOwnScroll();
			output.scrollTop = this.#outputMap.toOutput(
				this.#reading,
				ours.scrollTop,
			);
		});
	}
}
