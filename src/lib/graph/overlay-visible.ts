import type { OverlayNode, OverlayPath, OverlayRefPill } from "../types.js";

export interface OverlayElements {
	readonly paths: readonly OverlayPath[];
	readonly dots: readonly OverlayNode[];
	readonly pills: readonly OverlayRefPill[];
}

/** The rows from `first` to `last`, both of them included. */
export interface RowSpan {
	readonly first: number;
	readonly last: number;
}

/** The elements that draw anything in `rows`. */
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
