import type { Attachment } from "svelte/attachments";

export const SURFACE = "[data-code-selection]";
/** `data-code-line` names the side, "" for a surface with one column. */
export const CELL = "[data-code-line]";

/** `side` is "" for a surface with one column, and no row's text holds its line
 *  break. Undefined for a row with no code on that side: a header, a thread,
 *  the empty half of a split row. */
export type CodeText = (side: string) => readonly (string | undefined)[];

const sources = new WeakMap<Element, CodeText>();

/** The page shows whitespace as glyphs and mounts only the rows in view, so
 *  copy reads the rows' text from `source` instead. Each code cell names its
 *  row with `data-row`. */
export function codeText(source: CodeText): Attachment<HTMLElement> {
	return (surface) => {
		sources.set(surface, source);
		return () => sources.delete(surface);
	};
}

export interface CodeSide {
	readonly surface: HTMLElement;
	/** "" for a surface with one column. */
	readonly side: string;
}

export function linesOf({ surface, side }: CodeSide) {
	return sources.get(surface)?.(side) ?? [];
}

export function cellsOf({ surface, side }: CodeSide): HTMLElement[] {
	return Array.from(surface.querySelectorAll<HTMLElement>(CELL)).filter(
		(cell) => (cell.dataset.codeLine ?? "") === side,
	);
}

export function rowOf(cell: HTMLElement) {
	return Number(cell.dataset.row);
}
