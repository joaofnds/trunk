import { flushSync, tick } from "svelte";
import type { DiffListHeights } from "./diff-list-heights.svelte.js";
import type { DiffListViewport } from "./diff-list-viewport.svelte.js";
import { revealDiffMatch } from "./reveal-diff-match.js";

interface Jump {
	/** The rows the jump was asked for, which a newer list outdates. */
	readonly items: readonly unknown[];
	readonly index: number;
	/** `top` puts the row at the top of the viewport. `reveal` scrolls the least
	 *  distance that shows it whole. */
	readonly to: "top" | "reveal";
	readonly onsettled: (() => void) | undefined;
}

/** Scrolls a diff's list to a row, once every row's height is known. Construct
 *  during component initialisation. */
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

	toTop(index: number, onsettled?: () => void): void {
		this.#start({ items: this.items(), index, to: "top", onsettled });
	}

	reveal(index: number, onsettled?: () => void): void {
		this.#start({ items: this.items(), index, to: "reveal", onsettled });
	}

	/** Shows the search's match in a row, which can be many wrapped lines below
	 *  the row's top. */
	revealMatch(index: number, onrevealed: (mark: HTMLElement) => void): void {
		this.reveal(index, () => {
			void tick().then(() => {
				const mark =
					this.viewport.rows?.querySelector<HTMLElement>("[data-diff-match]");
				if (!this.viewport.element || !mark) return;

				revealDiffMatch(mark);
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

	#land({ items, index, to, onsettled }: Jump): void {
		const row = Math.max(0, Math.min(index, items.length - 1));
		const offsets = this.heights.offsets;
		if (to === "top") this.viewport.scrollTo(offsets[row]);
		else this.viewport.reveal(offsets[row], offsets[row + 1]);

		onsettled?.();
	}
}
