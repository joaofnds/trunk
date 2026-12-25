import {
	horizontal,
	type ScrollAxis,
	type ScrollAxisExtent,
} from "./scroll-axis.js";

/** An offset a component keeps itself rather than leaving to the engine, such
 *  as the commit list's Graph pan. No `scroll` event reports it, so the
 *  component announces the moves it wants a thumb for with `announcePan`. */
export interface Pan {
	extent(pane: HTMLElement): ScrollAxisExtent;
	scrollTo(offset: number): void;
}

export const PAN_EVENT = "scrollbar-activity:pan";

declare global {
	interface DocumentEventMap {
		readonly [PAN_EVENT]: CustomEvent<Pan>;
	}
}

export function announcePan(pane: HTMLElement, pan: Pan): void {
	pane.dispatchEvent(new CustomEvent(PAN_EVENT, { detail: pan }));
}

export function panAxis(pan: Pan): ScrollAxis {
	return {
		...horizontal,
		movesWithPane: true,
		extent: (el) => pan.extent(el),
		scrollTo: (_el, offset) => pan.scrollTo(offset),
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
