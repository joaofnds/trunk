import { onDestroy } from "svelte";
import type { Attachment } from "svelte/attachments";
import { itemAt } from "../item-at.js";
import type { Scheduler } from "../scheduler.js";
import { adjacentStop, type StopJump } from "./diff-nav.js";
import { RowFlash } from "./row-flash.svelte.js";

export class RenderedChanges {
	viewport: HTMLElement | null = null;
	readonly #blocks = new Map<number, HTMLElement>();
	readonly #flash: RowFlash;
	#lastJump: StopJump | null = null;

	constructor(scheduler: Scheduler) {
		this.#flash = new RowFlash(scheduler);
		onDestroy(() => this.#flash.stop());
	}

	mark(change: number | null): Attachment<HTMLElement> {
		return (block) => {
			if (change === null) return;

			this.#blocks.set(change, block);

			return () => {
				// A block drawn anew takes the change before the old one goes.
				if (this.#blocks.get(change) === block) this.#blocks.delete(change);
			};
		};
	}

	lit(change: number | null): boolean {
		return change !== null && this.#flash.lit(change);
	}

	step(direction: 1 | -1) {
		const pane = this.viewport;
		if (!pane) return;

		// The columns of a side by side view mount apart from each other, so the
		// blocks can arrive out of order.
		const changes = Array.from(this.#blocks).sort(([a], [b]) => a - b);
		const origin =
			pane.getBoundingClientRect().top + pane.clientTop - pane.scrollTop;
		const stops = changes.map(
			([, block]) => block.getBoundingClientRect().top - origin,
		);
		const ordinal = adjacentStop(
			stops,
			pane.scrollTop,
			direction,
			this.#lastJump,
		);
		if (ordinal < 0) return;

		const change = itemAt(changes, ordinal)[0];
		pane.scrollTop = itemAt(stops, ordinal);
		this.#flash.show(change, change + 1);
		this.#lastJump = { ordinal, top: pane.scrollTop };
	}

	onscroll() {
		if (this.#lastJump?.top !== this.viewport?.scrollTop) this.#lastJump = null;
	}

	reset() {
		this.#lastJump = null;
		this.#flash.stop();
	}
}
