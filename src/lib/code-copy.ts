import type { Attachment } from "svelte/attachments";

/** The text a surface's row of code holds on one side, "" for a surface with
 *  one column, without its line break. Undefined where the row holds no code
 *  on that side: a header, a thread, the empty half of a split row. */
export type CodeText = (row: number, side: string) => string | undefined;

/** A surface whose rows copy reads from its model. */
export const SURFACE = "[data-code-selection]";
/** One row's code on one side, named by `data-code-line`, "" for a surface
 *  with one column. */
export const CELL = "[data-code-line]";
const PROSE = "[data-prose-selection], .markdown-body";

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

/** A place in a side's text. A column one past the row's text stands after
 *  its line break. */
interface Point {
	row: number;
	column: number;
}

function closest(node: Node | null, selector: string) {
	const element = node instanceof Element ? node : node?.parentElement;
	return element?.closest<HTMLElement>(selector) ?? undefined;
}

/** The row a code cell shows, which it names with `data-row`. */
export function rowOf(cell: HTMLElement) {
	return Number(cell.dataset.row);
}

function lineOf(source: CodeText, side: string, row: number) {
	return `${source(row, side) ?? ""}\n`;
}

function contentsOf(cell: HTMLElement) {
	const range = cell.ownerDocument.createRange();
	range.selectNodeContents(cell);
	return range;
}

/** A point inside one of the side's cells keeps its column, counted in the
 *  characters the cell shows, which stand one for one for the row's text.
 *  Any other point stands where the next of the side's cells starts, or after
 *  the last one's line break when no cell follows it. */
function pointAt(
	node: Node,
	offset: number,
	cells: readonly HTMLElement[],
	measure: (row: number) => string,
): Point {
	for (const cell of cells) {
		const contents = contentsOf(cell);
		const place = contents.comparePoint(node, offset);
		if (place < 0) return { row: rowOf(cell), column: 0 };
		if (place > 0) continue;

		contents.setEnd(node, offset);
		const row = rowOf(cell);
		return {
			row,
			column: Math.min(contents.toString().length, measure(row).length),
		};
	}

	const last = cells.at(-1);
	if (!last) throw new Error("A code selection needs a cell to start in.");
	const row = rowOf(last);
	return { row, column: measure(row).length };
}

function before(a: Point, b: Point) {
	return a.row < b.row || (a.row === b.row && a.column <= b.column);
}

/** Where a selection made in a code surface starts and ends on the side it
 *  starts on, in reading order. */
interface SelectedEnds {
	surface: HTMLElement;
	source: CodeText;
	side: string;
	start: Point;
	end: Point;
}

/** The ends of `selection` in the rows of the code surface it starts in.
 *  Undefined where it starts outside code, or reaches past its surface or
 *  into prose. */
function endsOf(selection: Selection): SelectedEnds | undefined {
	const { anchorNode, focusNode } = selection;
	if (selection.isCollapsed || !anchorNode || !focusNode) return;

	const anchorCell = closest(anchorNode, CELL);
	const surface = closest(anchorCell ?? null, SURFACE);
	const source = surface && sources.get(surface);
	if (!anchorCell || !surface || !source) return;
	if (closest(focusNode, SURFACE) !== surface || closest(focusNode, PROSE))
		return;

	const side = anchorCell.dataset.codeLine ?? "";
	const cells = Array.from(surface.querySelectorAll<HTMLElement>(CELL)).filter(
		(cell) => (cell.dataset.codeLine ?? "") === side,
	);
	const measure = (row: number) => lineOf(source, side, row);
	const anchor = pointAt(anchorNode, selection.anchorOffset, cells, measure);
	const focus = pointAt(focusNode, selection.focusOffset, cells, measure);
	const [start, end] = before(anchor, focus)
		? [anchor, focus]
		: [focus, anchor];

	return { surface, source, side, start, end };
}

/** The text a copy of `selection` puts on the clipboard, read from the rows of
 *  the code surface it starts in and only from the side it starts on.
 *  Undefined where copy is the page's own: a selection that starts outside
 *  code, or one that reaches past its surface or into prose. */
export function copiedCode(selection: Selection): string | undefined {
	const ends = endsOf(selection);
	if (!ends) return;

	const { source, side, start, end } = ends;
	let text = "";
	for (let row = start.row; row <= end.row; row++) {
		if (source(row, side) === undefined) continue;

		const line = lineOf(source, side, row);
		const from = row === start.row ? start.column : 0;
		const to = row === end.row ? end.column : line.length;
		text += line.slice(from, to);
	}

	return text;
}

/** A stretch of one row's code on one side, `from` to `to` in the UTF-16
 *  units of the row's text. */
export interface SelectedCode {
	row: number;
	side: string;
	from: number;
	to: number;
}

/** The stretch of one row's code `selection` holds in `surface`. A selection
 *  that runs on to the start of the next row holds its row through the end of
 *  its text. Undefined where it holds none, or text on more than one row. */
export function selectedCode(
	selection: Selection,
	surface: HTMLElement,
): SelectedCode | undefined {
	const ends = endsOf(selection);
	if (ends?.surface !== surface) return;

	const { source, side, start, end } = ends;
	const text = source(start.row, side);
	const oneRow = end.row === start.row;
	const toNextRow = end.row === start.row + 1 && end.column === 0;
	if (text === undefined || !(oneRow || toNextRow)) return;

	const to = oneRow ? Math.min(end.column, text.length) : text.length;
	if (start.column >= to) return;

	return { row: start.row, side, from: start.column, to };
}

function editable(target: EventTarget | null) {
	return (
		target instanceof HTMLInputElement ||
		target instanceof HTMLTextAreaElement ||
		(target instanceof HTMLElement && target.isContentEditable)
	);
}

/** Copies code selections as the text of their rows. */
export function installCodeCopy(document: Document) {
	function copy(event: ClipboardEvent) {
		if (event.defaultPrevented || !event.clipboardData) return;
		if (editable(event.target)) return;

		const selection = document.getSelection();
		const text = selection ? copiedCode(selection) : undefined;
		if (text === undefined) return;

		event.preventDefault();
		event.clipboardData.setData("text/plain", text);
	}

	document.addEventListener("copy", copy);
	return () => document.removeEventListener("copy", copy);
}
