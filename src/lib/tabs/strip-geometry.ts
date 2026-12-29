const SCROLL_EDGE = 36;
const FASTEST_SCROLL = 960;
const SPEED_FOR_A_PIXEL = 20;

export interface Point {
	readonly x: number;
	readonly y: number;
}

export interface SlotBounds {
	readonly left: number;
	readonly right: number;
	readonly paintedLeft: number;
}

export interface StripGeometry {
	readonly bounds: DOMRect;
	readonly places: readonly SlotBounds[];
	readonly scrollLeft: number;
	/** The space after the last slot, which each other's place already holds. */
	readonly trailingMargin: number;
}

export function scrolledBy(
	geometry: StripGeometry,
	distance: number,
): StripGeometry {
	if (distance === 0) return geometry;

	return {
		...geometry,
		scrollLeft: geometry.scrollLeft + distance,
		places: geometry.places.map(({ left, right, paintedLeft }) => ({
			left: left - distance,
			right: right - distance,
			paintedLeft: paintedLeft - distance,
		})),
	};
}

/** In pixels a second. */
export function edgeScroll(at: Point, bounds: DOMRect): number {
	if (!inStrip(at, bounds)) return 0;

	const { left, right } = bounds;
	const depth =
		at.x < (left + right) / 2
			? Math.min(0, at.x - left - SCROLL_EDGE)
			: Math.max(0, at.x - right + SCROLL_EDGE);

	return (
		Math.sign(depth) *
		Math.min(Math.abs(depth) * SPEED_FOR_A_PIXEL, FASTEST_SCROLL)
	);
}

export function inStrip(
	{ x, y }: Point,
	{ left, right, top, bottom }: DOMRect,
): boolean {
	return x >= left && x <= right && y >= top && y <= bottom;
}
