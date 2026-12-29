import type { GraphCommit } from "../../../lib/command-replies.js";
import { MESSAGE_FLOOR } from "../../../lib/graph/column-widths.js";
import { makeCommit } from "../factories.js";
import { columnHeader } from "../graph-columns.js";
import { stubTextWidth } from "../text-canvas.js";
import { listViewport } from "./graph-panning.js";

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

	for (const [row, summary] of summariesIn(container).entries()) {
		summary.getBoundingClientRect = () =>
			({
				top: row * SUMMARY_ROW,
				bottom: (row + 1) * SUMMARY_ROW,
				width: shown,
			}) as DOMRect;
	}
}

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
