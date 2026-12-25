import { onMount } from "svelte";
import type { ContentMode } from "../files/diff-modes.js";
import { RowFlash } from "../row-flash.svelte.js";
import type { Scheduler } from "../scheduler.js";
import type { DiffListHandle } from "./diff-list-handle.js";
import { type StopJump, type StopPosition, stopPosition } from "./diff-nav.js";
import type { DiffRowModel } from "./diff-rows.js";
import { changeRunEnd, stepRows } from "./diff-steps.js";

interface SteppedView {
	readonly model: () => DiffRowModel;
	readonly list: () => DiffListHandle | null;
	/** Whether the rows show hunks or the file whole, which decides what `]`
	 *  and `[` step between. */
	readonly content: () => ContentMode;
}

/** A jump and the rows it was taken over: a refetch rebuilds them, and the step
 *  at an ordinal of the old rows is not the step at that ordinal now. */
interface Jump extends StopJump {
	readonly model: DiffRowModel;
	readonly list: DiffListHandle;
	readonly scrollRevision: number;
}

/** Steps the reader through a diff's changes, lighting the one they land on.
 *  Construct during component initialisation. */
export class DiffStepper {
	readonly #steps = $derived.by(() =>
		stepRows(this.view.model(), this.view.content()),
	);
	readonly #position = $derived.by(() => this.#findPosition());
	#lastJump = $state.raw<Jump | null>(null);
	readonly #flash: RowFlash;

	constructor(
		private readonly view: SteppedView,
		scheduler: Scheduler,
	) {
		this.#flash = new RowFlash(scheduler);
		onMount(() => () => this.#flash.stop());
	}

	get position(): StopPosition | null {
		return this.#position;
	}

	step(direction: 1 | -1): void {
		const list = this.view.list();
		if (!list || !this.#position) return;

		const { next, previous } = this.#position;
		const ordinal = direction === 1 ? next : previous;
		if (ordinal < 0) return;

		const start = this.#steps[ordinal];
		list.scrollToIndex(start, () => {
			this.#flash.show(start, this.#endOfStep(start));
			this.#lastJump = {
				ordinal,
				top: list.topIndex(),
				model: this.view.model(),
				list,
				scrollRevision: list.verticalScrollRevision(),
			};
		});
	}

	/** Lights a hunk's header. A file shown whole draws none. */
	flashHeader(ordinal: number): void {
		const nav = this.view.model().hunkNav[ordinal];
		if (nav && this.view.content() === "hunk") {
			this.#flash.show(nav.rowIndex, nav.rowIndex + 1);
		}
	}

	lit(index: number): boolean {
		return this.#flash.lit(index);
	}

	/** A file shown whole has no headers, so a step there lights the run of
	 *  changed lines it lands on. */
	#endOfStep(start: number): number {
		return this.view.content() === "hunk"
			? start + 1
			: changeRunEnd(this.view.model(), start);
	}

	#findPosition(): StopPosition | null {
		const list = this.view.list();
		if (!list?.isReady()) return null;

		const jump = this.#lastJump;
		const stillThere =
			jump?.model === this.view.model() &&
			jump.list === list &&
			jump.scrollRevision === list.verticalScrollRevision();

		return stopPosition(this.#steps, list.topIndex(), stillThere ? jump : null);
	}
}
