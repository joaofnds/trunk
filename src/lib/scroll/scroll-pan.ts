import {
	horizontal,
	type ScrollAxis,
	type ScrollAxisExtent,
} from "./scroll-axis.js";

/** An offset a component keeps itself rather than leaving to the engine, such
 *  as the commit list's Graph pan. No `scroll` event reports it, so the
 *  component announces the moves it wants a thumb for with `announcePan`. */
export interface Pan {
	/** The pan's track, measured along the bottom edge of the pane it pans in. */
	extent(pane: HTMLElement): ScrollAxisExtent;
	scrollTo(offset: number): void;
}

export const PAN_EVENT = "scrollbar-activity:pan";

declare global {
	interface DocumentEventMap {
		readonly [PAN_EVENT]: CustomEvent<Pan>;
	}
}

/** Shows a thumb for a pan that just moved, as a scroll of its pane would. */
export function announcePan(pane: HTMLElement, pan: Pan): void {
	pane.dispatchEvent(new CustomEvent(PAN_EVENT, { detail: pan }));
}

/** The axis a pan moves along, whose band is a column of the table its pane
 *  scrolls. */
export function panAxis(pan: Pan): ScrollAxis {
	return {
		...horizontal,
		movesWithPane: true,
		extent: (el) => pan.extent(el),
		scrollTo: (_el, offset) => pan.scrollTo(offset),
		// A pan's band runs past its pane wherever the pane has scrolled the
		// column it is out of view, and the thumb stops at the pane's edge too.
		place(thumb, { pane: el, geometry: { start, length } }) {
			const pane = el.getBoundingClientRect();
			const shownStart = Math.max(start, pane.left);
			const shownEnd = Math.min(start + length, pane.right);

			horizontal.place(thumb, {
				pane: el,
				geometry: {
					start: shownStart,
					length: Math.max(0, shownEnd - shownStart),
				},
			});
		},
	};
}
