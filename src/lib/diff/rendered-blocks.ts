import type { MarkdownRow } from "../command-replies.js";
import type { ContentMode } from "../files/diff-modes.js";
import type { BlockSource } from "../markdown.js";
import type { Markup } from "../markup.js";
import type { RenderedRow } from "./rendered-rows.js";

type ChangedRow = Extract<MarkdownRow, { readonly kind: "changed" }>;

export interface RenderedBlock {
	readonly tint: "added" | "removed" | null;
	readonly html: Markup;
	readonly source: BlockSource;
	readonly wash: boolean;
}

interface InlineRow {
	readonly blocks: readonly RenderedBlock[];
	readonly note: string | null;
}

export interface SplitRow {
	readonly before: RenderedBlock | null;
	readonly after: RenderedBlock | null;
	readonly change: number | null;
}

type SplitSegment =
	| { readonly kind: "rows"; readonly rows: readonly SplitRow[] }
	| { readonly kind: "hidden"; readonly lines: number }
	| { readonly kind: "comment" };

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
