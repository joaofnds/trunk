import type { MarkdownRow } from "../../../lib/command-replies.js";
import type { RenderedRow } from "../../../lib/diff/rendered-rows.js";
import { renderedRows } from "../../../lib/diff/rendered-rows.js";
import { aMarkup } from "../markup.js";

type UnchangedRow = Extract<MarkdownRow, { readonly kind: "unchanged" }>;
type ChangedRow = Extract<MarkdownRow, { readonly kind: "changed" }>;

export function aParagraph(
	text: string,
	first: number,
	last = first,
): UnchangedRow {
	return {
		kind: "unchanged",
		blockKind: "paragraph",
		html: aMarkup(text),
		afterStart: first,
		afterEnd: last,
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

export function anAddition(
	text: string,
	first: number,
	last = first,
): MarkdownRow {
	return {
		kind: "added",
		html: aMarkup(text),
		afterStart: first,
		afterEnd: last,
	};
}

export function aRemoval(
	text: string,
	{
		first,
		last = first,
		anchor,
	}: { first: number; last?: number; anchor: number },
): MarkdownRow {
	return {
		kind: "removed",
		html: aMarkup(text),
		beforeStart: first,
		beforeEnd: last,
		afterAnchor: anchor,
	};
}

export function rowText(row: MarkdownRow): string {
	return row.kind === "changed" ? row.afterHtml.markup : row.html.markup;
}

function drawnText(rows: readonly RenderedRow[]): string[] {
	return rows.map((drawn) =>
		drawn.kind === "hidden" ? `${drawn.lines} hidden` : rowText(drawn.row),
	);
}

export function drawnHunks(
	rows: readonly MarkdownRow[],
	{
		changedLines,
		contextLines,
	}: { changedLines: readonly number[]; contextLines: number },
) {
	const drawn = renderedRows(
		{ rows, changedLines, whitespaceOnly: false },
		{ contentMode: "hunk", contextLines },
	);

	return drawnText(drawn);
}
