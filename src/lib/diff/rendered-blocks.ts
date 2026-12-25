import type { MarkdownRow } from "../command-replies.js";
import type { ContentMode } from "../files/diff-modes.js";
import type { BlockSource } from "../markdown.js";
import type { Markup } from "../markup.js";
import type { RenderedRow } from "./rendered-rows.js";

type ChangedRow = Extract<MarkdownRow, { readonly kind: "changed" }>;

/** One block of the rendered document, as one column or the single stream
 *  draws it. */
export interface RenderedBlock {
	readonly tint: "added" | "removed" | null;
	readonly html: Markup;
	readonly source: BlockSource;
	/** Whether the tint fills the block, or only its rail shows because what
	 *  changed inside it is marked already. */
	readonly wash: boolean;
}

/** What a row draws in the single stream. */
interface InlineRow {
	readonly blocks: readonly RenderedBlock[];
	/** Said under the blocks when nothing in them could be marked. */
	readonly note: string | null;
}

/** What a row draws side by side, null where that side has no such block. */
export interface SplitRow {
	readonly before: RenderedBlock | null;
	readonly after: RenderedBlock | null;
	readonly change: number | null;
}

/** A stretch of the side by side view that pans as one. */
type SplitSegment =
	| { readonly kind: "rows"; readonly rows: readonly SplitRow[] }
	| { readonly kind: "hidden"; readonly lines: number }
	| { readonly kind: "comment" };

/** A changed row draws one copy with its edits marked inside it. Code, a dense
 *  rewrite and a changed structure have no such copy, so they draw the block as
 *  it was over the block as it is. */
export function inlineRow(
	row: MarkdownRow,
	contentMode: ContentMode,
): InlineRow {
	if (row.kind !== "changed") return { blocks: [soleBlock(row)], note: null };

	// Only a reflow renders the same words, and with no word to mark its block
	// would have no stated reason to be there.
	const note = row.rendersIdentically
		? "Reflowed but renders identically"
		: null;
	const merged = mergedCopy(row, contentMode);
	if (merged) {
		const block = {
			tint: null,
			html: merged,
			source: afterLines(row),
			wash: true,
		};
		return { blocks: [block], note };
	}

	const pair = bothCopies(row, {
		before: row.beforeHtml,
		after: row.afterHtml,
	});
	return { blocks: [pair.before, pair.after], note };
}

/** The rows of the side by side view, cut where lines are hidden and where the
 *  open comment goes, under `commentRow`. */
export function splitSegments(
	rows: readonly RenderedRow[],
	contentMode: ContentMode,
	commentRow: MarkdownRow | undefined,
): SplitSegment[] {
	const segments: SplitSegment[] = [];
	let run: SplitRow[] = [];
	const endRun = () => {
		if (run.length > 0) segments.push({ kind: "rows", rows: run });
		run = [];
	};

	for (const drawn of rows) {
		if (drawn.kind === "hidden") {
			endRun();
			segments.push(drawn);
			continue;
		}

		run.push({ ...columns(drawn.row, contentMode), change: drawn.change });
		if (drawn.row === commentRow) {
			endRun();
			segments.push({ kind: "comment" });
		}
	}
	endRun();

	return segments;
}

function columns(row: MarkdownRow, contentMode: ContentMode) {
	switch (row.kind) {
		case "unchanged":
			return { before: soleBlock(row), after: soleBlock(row) };
		case "added":
			return { before: null, after: soleBlock(row) };
		case "removed":
			return { before: soleBlock(row), after: null };
		case "changed":
			return bothCopies(row, columnCopies(row, contentMode));
	}
}

function soleBlock(row: Exclude<MarkdownRow, ChangedRow>): RenderedBlock {
	switch (row.kind) {
		case "unchanged":
			return {
				tint: null,
				html: row.html,
				source: afterLines(row),
				wash: true,
			};
		case "added":
			return {
				tint: "added",
				html: row.html,
				source: afterLines(row),
				wash: true,
			};
		case "removed":
			return {
				tint: "removed",
				html: row.html,
				source: { side: "old", first: row.beforeStart, last: row.beforeEnd },
				wash: true,
			};
	}
}

interface Copies {
	readonly before: Markup;
	readonly after: Markup;
}

function bothCopies(row: ChangedRow, { before: was, after: is }: Copies) {
	const wash = !row.hasTints;
	const [first, last] = row.beforeSpan;
	return {
		before: {
			tint: "removed",
			html: was,
			source: { side: "old", first, last },
			wash,
		},
		after: { tint: "added", html: is, source: afterLines(row), wash },
	} satisfies Record<string, RenderedBlock>;
}

/** The copy of a list or table to draw: the one with its far unchanged items
 *  folded in hunk mode, where the row has one, and the whole one otherwise. */
function mergedCopy(
	row: ChangedRow,
	contentMode: ContentMode,
): Markup | undefined {
	const folded =
		contentMode === "hunk" ? drawable(row.hunkMergedHtml) : undefined;

	return folded ?? drawable(row.mergedHtml);
}

/** Both columns fold together or not at all, so they hide the same items. */
function columnCopies(row: ChangedRow, contentMode: ContentMode): Copies {
	const before = drawable(row.hunkBeforeHtml);
	const after = drawable(row.hunkAfterHtml);
	if (contentMode === "hunk" && before && after) return { before, after };

	return { before: row.beforeHtml, after: row.afterHtml };
}

function drawable(html: Markup | undefined): Markup | undefined {
	return html?.markup ? html : undefined;
}

function afterLines(row: {
	afterStart: number;
	afterEnd: number;
}): BlockSource {
	return { side: "new", first: row.afterStart, last: row.afterEnd };
}
