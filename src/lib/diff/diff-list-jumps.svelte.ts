import { flushSync, tick } from "svelte";
import { itemAt } from "../item-at.js";
import type { RowLanding } from "./diff-list-handle.js";
import type { DiffListHeights } from "./diff-list-heights.svelte.js";
import type { DiffListViewport } from "./diff-list-viewport.svelte.js";
import { revealDiffMatch } from "./reveal-diff-match.js";

interface Jump {
	readonly items: readonly unknown[];
	readonly index: number;
	readonly scroll: (top: number, bottom: number) => void;
	readonly onsettled: (() => void) | undefined;
}

/** Waits until every row's height is known. Construct during component
 *  initialisation. */
export class DiffListJumps {
	#waiting = $state.raw<Jump | null>(null);

	constructor(
		private readonly heights: DiffListHeights,
		private readonly viewport: DiffListViewport,
		private readonly items: () => readonly unknown[],
	) {
		$effect(() => {
			const jump = this.#waiting;
			if (jump && this.heights.ready) {
				void tick().then(() => this.#arrive(jump));
			}
		});
	}

	toTop(index: number, landing?: RowLanding): void {
		const above = landing?.above ?? 0;
		this.#start({
			items: this.items(),
			index,
			scroll: (top) => this.viewport.scrollTo(Math.max(0, top - above)),
			onsettled: landing?.onsettled,
		});
	}

	reveal(index: number, onsettled?: () => void): void {
		this.#start({
			items: this.items(),
			index,
			scroll: (top, bottom) => this.viewport.reveal(top, bottom),
			onsettled,
		});
	}

	revealMatch(index: number, onrevealed: (mark: HTMLElement) => void): void {
		this.reveal(index, () => {
			void tick().then(() => {
				const mark =
					this.viewport.rows?.querySelector<HTMLElement>("[data-diff-match]");
				const viewport = this.viewport.element;
				if (!viewport || !mark) return;

				revealDiffMatch(mark, viewport);
				// A second Find step can arrive before the native scroll event.
				flushSync(() => this.viewport.follow());
				onrevealed(mark);
			});
		});
	}

	#start(jump: Jump): void {
		if (!this.viewport.element || jump.items.length === 0) return;

		if (this.heights.sections.length === 0) this.#land(jump);
		else this.#waiting = jump;
	}

	#arrive(jump: Jump): void {
		if (jump !== this.#waiting) return;

		this.#waiting = null;
		if (!this.viewport.element || this.items() !== jump.items) return;

		this.heights.sync();
		this.#land(jump);
	}

	#land({ items, index, scroll, onsettled }: Jump): void {
		const row = Math.max(0, Math.min(index, items.length - 1));
		const offsets = this.heights.offsets;
		scroll(itemAt(offsets, row), itemAt(offsets, row + 1));

		onsettled?.();
	}
}
