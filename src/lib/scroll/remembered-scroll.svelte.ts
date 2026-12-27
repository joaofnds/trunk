import type { ScrollPlaces } from "./scroll-places.js";

interface RememberedScrollView {
	/** One value, or null while the scroller shows nothing. */
	readonly shown: () => string | null;
	/** Whether what it shows is all drawn, so it can scroll. */
	readonly ready: () => boolean;
	readonly scroller: () => HTMLElement | undefined;
	readonly places: () => ScrollPlaces;
}

/** A thing shown for the first time starts at its top. Construct during
 *  component initialisation. */
export class RememberedScroll {
	#placed: string | null = null;

	constructor(private readonly view: RememberedScrollView) {
		$effect(() => {
			const shown = view.shown();
			const scroller = view.scroller();
			if (!scroller || !view.ready() || shown === this.#placed) return;

			this.#placed = shown;
			scroller.scrollTop = shown === null ? 0 : view.places().topOf(shown);
		});
	}

	/** A scroller that empties to show something else moves too, before that
	 *  thing is placed. */
	readonly onscroll = (): void => {
		const shown = this.view.shown();
		const scroller = this.view.scroller();
		if (scroller && shown !== null && shown === this.#placed) {
			this.view.places().leave(shown, scroller.scrollTop);
		}
	};
}
