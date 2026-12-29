const THUMB_INSET_PX = 3;
const MIN_THUMB_LENGTH_PX = 24;

export interface ScrollAxisExtent {
	readonly trackStart: number;
	readonly trackLength: number;
	readonly offset: number;
	readonly scrollLength: number;
	readonly clientLength: number;
}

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

interface ScrolledPane {
	readonly pane: HTMLElement;
	readonly geometry: ThumbGeometry;
}

export interface ScrollAxis {
	readonly name: "vertical" | "horizontal";
	readonly movesWithPane: boolean;
	extent(element: HTMLElement): ScrollAxisExtent;
	pointerCoordinate(event: PointerEvent): number;
	scrollTo(element: HTMLElement, offset: number): void;
	place(thumb: HTMLElement, against: ScrolledPane): void;
}

export const vertical: ScrollAxis = {
	name: "vertical",
	movesWithPane: false,
	extent(element) {
		const rect = element.getBoundingClientRect();
		return {
			trackStart: rect.top,
			trackLength: rect.height,
			offset: element.scrollTop,
			scrollLength: element.scrollHeight,
			clientLength: element.clientHeight,
		};
	},
	pointerCoordinate: (event) => event.clientY,
	scrollTo(element, offset) {
		element.scrollTop = offset;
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
	extent(element) {
		const rect = element.getBoundingClientRect();
		return {
			trackStart: rect.left,
			trackLength: rect.width,
			offset: element.scrollLeft,
			scrollLength: element.scrollWidth,
			clientLength: element.clientWidth,
		};
	},
	pointerCoordinate: (event) => event.clientX,
	scrollTo(element, offset) {
		element.scrollLeft = offset;
	},
	place(thumb, { pane, geometry: { start, length } }) {
		const rect = pane.getBoundingClientRect();

		thumb.style.left = `${start}px`;
		thumb.style.width = `${length}px`;
		thumb.style.bottom = `${window.innerHeight - rect.bottom + THUMB_INSET_PX}px`;
	},
};
