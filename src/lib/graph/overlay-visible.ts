import type { OverlayNode } from "./active-lanes.js";
import type { OverlayPath } from "./overlay-paths.js";
import type { OverlayRefPill } from "./ref-pill-data.js";

export interface OverlayElements {
	readonly paths: readonly OverlayPath[];
	readonly dots: readonly OverlayNode[];
	readonly pills: readonly OverlayRefPill[];
}

interface RowSpan {
	readonly first: number;
	readonly last: number;
}

export function getVisibleOverlayElements(
	{ paths, dots, pills }: OverlayElements,
	{ first, last }: RowSpan,
): OverlayElements {
	return {
		paths: paths.filter(
			({ minRow, maxRow }) => maxRow >= first && minRow <= last,
		),
		dots: dots.filter(({ y }) => y >= first && y <= last),
		pills: pills.filter(
			({ rowIndex }) => rowIndex >= first && rowIndex <= last,
		),
	};
}
