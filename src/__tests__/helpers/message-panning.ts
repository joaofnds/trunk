import type { GraphCommit } from "../../lib/command-replies.js";
import { MESSAGE_FLOOR } from "../../lib/graph/column-widths.js";
import { makeCommit } from "./factories.js";
import { columnHeader } from "./graph-columns.js";
import { listViewport } from "./graph-panning.js";
import { stubTextWidth } from "./text-canvas.js";

/** How tall `layOutSummaries` lays a row. */
export const SUMMARY_ROW = 28;

// jsdom lays out no text, so a range is as wide as the stubbed font measures what
// it holds. The Message column's pan measures each summary this way.
Range.prototype.getBoundingClientRect ??= function (this: Range) {
	return { width: stubTextWidth(this.toString()) } as DOMRect;
};

export function commitsSaying(
	summaries: readonly string[],
	{ stashes = [] }: { stashes?: readonly string[] } = {},
): GraphCommit[] {
	return [
		...summaries.map((summary) => ({ summary, is_stash: false })),
		...stashes.map((summary) => ({ summary, is_stash: true })),
	].map((said, i) =>
		makeCommit({ oid: `${i}`.repeat(40).slice(0, 40), ...said }),
	);
}

export function summariesIn(container: HTMLElement): HTMLElement[] {
	return Array.from(
		container.querySelectorAll<HTMLElement>("[data-testid=commit-row-summary]"),
	);
}

/** Lays out what jsdom does not: the Message column `width` wide, each row showing
 *  `shown` of its summary, the rows stacked from the top of the table, and the list
 *  showing the part of them from `top` to `bottom`. */
export function layOutSummaries(
	container: HTMLElement,
	{ width = MESSAGE_FLOOR, shown = 100, top = 0, bottom = 400 } = {},
): void {
	const header = columnHeader(container).querySelector(
		"[data-column=message]",
	) as HTMLElement;
	header.getBoundingClientRect = () => ({ width }) as DOMRect;
	listViewport(container).getBoundingClientRect = () =>
		({ top, bottom, left: 0, right: 700, width: 700 }) as DOMRect;

	summariesIn(container).forEach((summary, row) => {
		summary.getBoundingClientRect = () =>
			({
				top: row * SUMMARY_ROW,
				bottom: (row + 1) * SUMMARY_ROW,
				width: shown,
			}) as DOMRect;
	});
}

/** How far each summary's text is moved left, from the top row down. */
export function summaryShifts(container: HTMLElement): number[] {
	return summariesIn(container).map(shiftOf);
}

function shiftOf(summary: HTMLElement): number {
	const text = summary.firstElementChild;
	if (!(text instanceof HTMLElement)) {
		throw new Error(`no text box in "${summary.textContent}"`);
	}

	return 0 - Number.parseFloat(text.style.marginLeft);
}

/** Every node under `root` whose attributes are written from here on. */
export function watchWrites(root: Element): () => Node[] {
	const written: Node[] = [];
	const writes = new MutationObserver((records) => {
		written.push(...records.map((record) => record.target));
	});
	writes.observe(root, { attributes: true, subtree: true });

	return () => [
		...written,
		...writes.takeRecords().map((record) => record.target),
	];
}
