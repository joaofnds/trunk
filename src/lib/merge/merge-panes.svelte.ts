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
import type { MergeSide, MergeSideRow } from "./merge-side-rows.js";

interface MergePanesView {
	readonly rows: MergeRows;
	readonly resolution: MergeResolution;
	/** The file on show. */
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
	/** The side the reader last moved in, whose lines the output follows. */
	#reading: MergeSide = "ours";
	/** Whether the scroll events that arrive come from a scroll made here. */
	#settling = false;
	#frame = 0;

	/** Pans the two sides together. */
	readonly pan = createHorizontalScrollSync();

	/** The rows on screen, with some to spare. */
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
		const { resolution } = this.view;
		return resolution.typed ? null : this.#outputMaps(resolution.taken);
	});

	constructor(
		private readonly scheduler: Scheduler,
		private readonly view: MergePanesView,
	) {
		this.#holdPlaceWhenRowsChange();
		this.#realignOutputWhenTakesChange();
		onDestroy(() => this.scheduler.cancelFrame(this.#frame));
	}

	/** The place among the file's conflicts of the one the reader is at. */
	get conflict(): number {
		return this.#conflict;
	}

	/** The region of the conflict the reader is at. */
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

	/** Hears which element shows the output, and that none does any more. */
	placeOutput(element: HTMLElement | undefined): void {
		this.#elements.output = element;
	}

	/** Scrolls an element as one of the sides. */
	hold(side: MergeSide): Attachment<HTMLElement> {
		return (element) => {
			this.#elements[side] = element;
			return () => {
				this.#elements[side] = undefined;
			};
		};
	}

	/** Hears how tall the sides are. */
	resize(height: number): void {
		this.#height = height;
	}

	/** Hears how many columns the output wraps at. */
	wrapOutput(columns: number): void {
		this.#outputColumns = columns;
	}

	/** Moves the other panes with one the reader scrolled. */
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

	/** Moves to the next conflict or the one before from the keyboard, taking
	 *  the focus to the same kind of control there. */
	step(direction: 1 | -1): void {
		const from = document.activeElement;
		const side = this.#elements.theirs?.contains(from) ? "theirs" : "ours";
		const fromLine = Boolean(from?.closest("[data-gutter-grip]"));
		if (direction === 1) this.next();
		else this.previous();

		const { region } = this;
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

	/** Unfolds a gap, handing the focus of the control that did it to the first
	 *  line it uncovers. */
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

	/** Where the reader is, to come back to, or null while no output is on
	 *  show. */
	position(): MergePosition | null {
		const { ours, output } = this.#elements;
		if (!(output instanceof HTMLTextAreaElement)) return null;

		const { rows } = this.view;
		return {
			conflict: this.#conflict,
			fullFile: rows.wholeFile,
			expanded: Array.from(rows.unfolded),
			sourceTop: ours?.scrollTop ?? 0,
			sourceLeft: ours?.scrollLeft ?? 0,
			outputTop: output.scrollTop,
			outputLeft: output.scrollLeft,
			start: output.selectionStart,
			end: output.selectionEnd,
			direction: output.selectionDirection,
		};
	}

	/** Goes to where the reader left a file that just opened, or to its first
	 *  conflict. */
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
		const { output } = this.#elements;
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

	/** Scrolls every pane to what the sides show at an offset, in place of any
	 *  scroll still under way. */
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

	/** Keeps the line at the top of the sides where it is when rows above it
	 *  fold, unfold or wrap, or the reader's conflict when they all do. */
	#holdPlaceWhenRowsChange(): void {
		const { rows } = this.view;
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
				const { ours } = this.#elements;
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

	/** Taking lines changes the output's height above the place on screen, so
	 *  the output lines up again with what the sides show. */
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
