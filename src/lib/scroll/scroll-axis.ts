const THUMB_INSET_PX = 3;
const MIN_THUMB_LENGTH_PX = 24;

/** One axis of a scroller: where its track sits on screen and how far its
 *  content runs past what the pane shows. */
export interface ScrollAxisExtent {
	readonly trackStart: number;
	readonly trackLength: number;
	readonly offset: number;
	readonly scrollLength: number;
	readonly clientLength: number;
}

/** Where a thumb starts on screen and how long it is. */
interface ThumbGeometry {
	readonly start: number;
	readonly length: number;
}

export function thumbGeometry(axis: ScrollAxisExtent): ThumbGeometry {
	const length = Math.max(
		MIN_THUMB_LENGTH_PX,
		axis.trackLength * (axis.clientLength / axis.scrollLength),
	);
	const maxOffset = axis.scrollLength - axis.clientLength;
	const travel = axis.trackLength - length;
	const start =
		axis.trackStart + (maxOffset > 0 ? (axis.offset / maxOffset) * travel : 0);

	return { start, length };
}

/** Where a thumb dragged this far leaves the content, the inverse of
 *  `thumbGeometry`. */
export function dragScrollPosition(drag: {
	startOffset: number;
	pointerTravel: number;
	trackLength: number;
	thumbLength: number;
	scrollLength: number;
	clientLength: number;
}): number {
	const travel = drag.trackLength - drag.thumbLength;
	if (travel <= 0) return drag.startOffset;

	const maxOffset = drag.scrollLength - drag.clientLength;
	const moved = drag.startOffset + (drag.pointerTravel / travel) * maxOffset;

	return Math.min(Math.max(moved, 0), maxOffset);
}

/** The pane a thumb is drawn over, and where along it. */
interface ScrolledPane {
	readonly pane: HTMLElement;
	readonly geometry: ThumbGeometry;
}

/** How the thumb reads, draws and drives one axis of a scroller. */
export interface ScrollAxis {
	readonly name: "vertical" | "horizontal";
	/** Whether a thumb already up moves when the pane scrolls either way. */
	readonly movesWithPane: boolean;
	extent(el: HTMLElement): ScrollAxisExtent;
	pointerCoordinate(event: PointerEvent): number;
	scrollTo(el: HTMLElement, offset: number): void;
	place(thumb: HTMLElement, against: ScrolledPane): void;
}

export const vertical: ScrollAxis = {
	name: "vertical",
	movesWithPane: false,
	extent(el) {
		const rect = el.getBoundingClientRect();
		return {
			trackStart: rect.top,
			trackLength: rect.height,
			offset: el.scrollTop,
			scrollLength: el.scrollHeight,
			clientLength: el.clientHeight,
		};
	},
	pointerCoordinate: (event) => event.clientY,
	scrollTo(el, offset) {
		el.scrollTop = offset;
	},
	place(thumb, { pane, geometry: { start, length } }) {
		const rect = pane.getBoundingClientRect();

		thumb.style.top = `${start}px`;
		thumb.style.height = `${length}px`;
		thumb.style.right = `${window.innerWidth - rect.right + THUMB_INSET_PX}px`;
	},
};

export const horizontal: ScrollAxis = {
	name: "horizontal",
	movesWithPane: false,
	extent(el) {
		const rect = el.getBoundingClientRect();
		return {
			trackStart: rect.left,
			trackLength: rect.width,
			offset: el.scrollLeft,
			scrollLength: el.scrollWidth,
			clientLength: el.clientWidth,
		};
	},
	pointerCoordinate: (event) => event.clientX,
	scrollTo(el, offset) {
		el.scrollLeft = offset;
	},
	place(thumb, { pane, geometry: { start, length } }) {
		const rect = pane.getBoundingClientRect();

		thumb.style.left = `${start}px`;
		thumb.style.width = `${length}px`;
		thumb.style.bottom = `${window.innerHeight - rect.bottom + THUMB_INSET_PX}px`;
	},
};
