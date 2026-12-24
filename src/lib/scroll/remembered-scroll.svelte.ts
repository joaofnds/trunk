import type { ScrollPlaces } from "./scroll-places.js";

interface RememberedScrollView {
	/** What the scroller shows, as one value, or null while it shows nothing. */
	readonly shown: () => string | null;
	/** Whether what it shows is all drawn, so it can scroll. */
	readonly ready: () => boolean;
	readonly scroller: () => HTMLElement | undefined;
	/** Outlives the scroller where the caller keeps it. */
	readonly places: () => ScrollPlaces;
}

/** Keeps one scroller's place in each thing it shows in turn. A thing shown for
 *  the first time starts at its top. Construct during component
 *  initialisation. */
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

	/** Hears that the scroller moved. One that empties to show something else
	 *  moves too, before that thing is placed. */
	readonly onscroll = (): void => {
		const shown = this.view.shown();
		const scroller = this.view.scroller();
		if (scroller && shown !== null && shown === this.#placed) {
			this.view.places().leave(shown, scroller.scrollTop);
		}
	};
}
