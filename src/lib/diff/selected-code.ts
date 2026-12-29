import { selectableCode } from "./code-selection.js";
import { type CodeSide, cellsOf, linesOf, rowOf } from "./code-surface.js";

/** A column one past the row's text stands after its line break. */
interface Point {
	readonly row: number;
	readonly column: number;
}

const PAST_EVERY_ROW: Point = { row: Number.POSITIVE_INFINITY, column: 0 };

/** `to` runs past the row's text where its line break is selected too. */
export interface Columns {
	readonly from: number;
	readonly to: number;
}

/** What a selection holds of the code it is in. A row draws its part and copy
 *  reads the text from here, so what is painted is what is copied. */
export class SelectedCode {
	private constructor(
		private readonly code: CodeSide,
		private readonly start: Point,
		private readonly end: Point,
	) {}

	/** Undefined for a selection of anything but code. */
	static in(selection: Selection): SelectedCode | undefined {
		if (selection.isCollapsed) return;

		const range = selection.getRangeAt(0);
		const document = range.startContainer.ownerDocument;
		const code = document ? selectableCode(document) : undefined;
		if (!code?.surface.contains(range.commonAncestorContainer)) return;

		return new SelectedCode(
			code,
			pointAt(range.startContainer, range.startOffset, code),
			pointAt(range.endContainer, range.endOffset, code),
		);
	}

	get text(): string {
		let text = "";
		for (const [row, line] of linesOf(this.code).entries()) {
			const columns = this.columnsOf(row);
			if (line === undefined || columns === undefined) continue;

			text += `${line}\n`.slice(columns.from, columns.to);
		}

		return text;
	}

	isIn({ surface, side }: CodeSide): boolean {
		return this.code.surface === surface && this.code.side === side;
	}

	columnsOf(row: number): Columns | undefined {
		if (row < this.start.row || row > this.end.row) return;

		const from = row === this.start.row ? this.start.column : 0;
		const to =
			row === this.end.row ? this.end.column : Number.POSITIVE_INFINITY;

		return from < to ? { from, to } : undefined;
	}
}

/** A point inside one of the side's cells keeps its column, counted in the
 *  characters the cell shows, which stand one for one for the row's text.
 *  Any other point stands where the next of the side's cells starts, or past
 *  every row when no cell follows it. */
function pointAt(node: Node, offset: number, code: CodeSide): Point {
	for (const cell of cellsOf(code)) {
		const contents = cell.ownerDocument.createRange();
		contents.selectNodeContents(cell);
		const place = contents.comparePoint(node, offset);
		if (place < 0) return { row: rowOf(cell), column: 0 };

		if (place > 0) continue;

		contents.setEnd(node, offset);
		return { row: rowOf(cell), column: contents.toString().length };
	}

	return PAST_EVERY_ROW;
}
