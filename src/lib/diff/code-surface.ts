import type { Attachment } from "svelte/attachments";

export const SURFACE = "[data-code-selection]";
/** One row's code on one side, named by `data-code-line`, "" for a surface
 *  with one column. */
export const CELL = "[data-code-line]";

/** The text of a surface's rows of code on one side, "" for a surface with one
 *  column, without their line breaks. A row that holds no code on that side is
 *  undefined: a header, a thread, the empty half of a split row. */
export type CodeText = (side: string) => readonly (string | undefined)[];

const sources = new WeakMap<Element, CodeText>();

/** Lets copy read the text of `surface`'s rows from `source` instead of from
 *  the page, which shows whitespace as glyphs and mounts only the rows in
 *  view. Each code cell names its row with `data-row`. */
export function codeText(source: CodeText): Attachment<HTMLElement> {
	return (surface) => {
		sources.set(surface, source);
		return () => sources.delete(surface);
	};
}

/** One side of one code surface. */
export interface CodeSide {
	readonly surface: HTMLElement;
	/** "" for a surface with one column. */
	readonly side: string;
}

export function linesOf({ surface, side }: CodeSide) {
	return sources.get(surface)?.(side) ?? [];
}

/** The side's cells the page holds, top to bottom. */
export function cellsOf({ surface, side }: CodeSide): HTMLElement[] {
	return Array.from(surface.querySelectorAll<HTMLElement>(CELL)).filter(
		(cell) => (cell.dataset.codeLine ?? "") === side,
	);
}

export function rowOf(cell: HTMLElement) {
	return Number(cell.dataset.row);
}
