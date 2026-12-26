import { selectableCode } from "./code-selection.js";
import { type CodeSide, cellsOf, linesOf, rowOf } from "./code-surface.js";

/** A place in a side's text. A column one past the row's text stands after
 *  its line break. */
interface Point {
	readonly row: number;
	readonly column: number;
}

function contentsOf(cell: HTMLElement) {
	const range = cell.ownerDocument.createRange();
	range.selectNodeContents(cell);
	return range;
}

/** A point inside one of the side's cells keeps its column, counted in the
 *  characters the cell shows, which stand one for one for the row's text.
 *  Any other point stands where the next of the side's cells starts, or at the
 *  end of its text when no cell follows it. */
function pointAt(node: Node, offset: number, code: CodeSide): Point {
	const lines = linesOf(code);
	for (const cell of cellsOf(code)) {
		const contents = contentsOf(cell);
		const place = contents.comparePoint(node, offset);
		if (place < 0) return { row: rowOf(cell), column: 0 };

		if (place > 0) continue;

		contents.setEnd(node, offset);
		const row = rowOf(cell);
		const pastBreak = (lines[row]?.length ?? 0) + 1;
		return { row, column: Math.min(contents.toString().length, pastBreak) };
	}

	return { row: lines.length, column: 0 };
}

/** The text a copy of `selection` puts on the clipboard, read from the rows of
 *  the code it lies in. Undefined where copy is the page's own, for a selection
 *  of anything else. */
export function copiedCode(selection: Selection): string | undefined {
	if (selection.isCollapsed) return;

	const range = selection.getRangeAt(0);
	const document = range.startContainer.ownerDocument;
	const code = document ? selectableCode(document) : undefined;
	if (!code?.surface.contains(range.commonAncestorContainer)) return;

	const start = pointAt(range.startContainer, range.startOffset, code);
	const end = pointAt(range.endContainer, range.endOffset, code);

	let text = "";
	for (const [row, line] of linesOf(code).entries()) {
		if (line === undefined || row < start.row || row > end.row) continue;

		const from = row === start.row ? start.column : 0;
		const to = row === end.row ? end.column : undefined;
		text += `${line}\n`.slice(from, to);
	}

	return text;
}

function editable(target: EventTarget | null) {
	return (
		target instanceof HTMLInputElement ||
		target instanceof HTMLTextAreaElement ||
		(target instanceof HTMLElement && target.isContentEditable)
	);
}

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
