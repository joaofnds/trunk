import type { DiffRow } from "../../lib/command-replies.js";
import type { RenderedRow } from "../../lib/rendered-rows.js";
import { aMarkup } from "./markup.js";

type UnchangedRow = Extract<DiffRow, { kind: "unchanged" }>;
type ChangedRow = Extract<DiffRow, { kind: "changed" }>;

export function aParagraph(text: string, line: number): UnchangedRow {
	return {
		kind: "unchanged",
		blockKind: "paragraph",
		html: aMarkup(text),
		afterStart: line,
		afterEnd: line,
	};
}

export function aHeading(text: string, line: number): UnchangedRow {
	return { ...aParagraph(text, line), blockKind: "heading" };
}

export function aChange(text: string, first: number, last = first): ChangedRow {
	return {
		kind: "changed",
		beforeHtml: aMarkup(`${text} before`),
		afterHtml: aMarkup(text),
		beforeSpan: [first, last],
		afterStart: first,
		afterEnd: last,
	};
}

/** A block added on `line`. */
export function anAddition(text: string, line: number): DiffRow {
	return {
		kind: "added",
		html: aMarkup(text),
		afterStart: line,
		afterEnd: line,
	};
}

/** A block on the old lines from `first` to `last`, gone from after the new
 *  file's `anchor` line. */
export function aRemoval(
	text: string,
	{
		first,
		last = first,
		anchor,
	}: { first: number; last?: number; anchor: number },
): DiffRow {
	return {
		kind: "removed",
		html: aMarkup(text),
		beforeStart: first,
		beforeEnd: last,
		afterAnchor: anchor,
	};
}

/** What a row reads as after the change. */
export function rowText(row: DiffRow): string {
	return row.kind === "changed" ? row.afterHtml.markup : row.html.markup;
}

/** What a reader goes through down the document, hidden lines included. */
export function drawnText(rows: readonly RenderedRow[]): string[] {
	return rows.map((drawn) =>
		drawn.kind === "hidden" ? `${drawn.lines} hidden` : rowText(drawn.row),
	);
}
