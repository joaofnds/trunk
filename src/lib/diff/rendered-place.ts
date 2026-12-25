import type {
	LineSpan,
	MarkdownDiff,
	MarkdownRow,
	SourceLineRewrite,
} from "../command-replies.js";
import type { ComposerPlace } from "../review/composer-place.js";

/** The row an open comment goes under, the last one its lines reach, or
 *  undefined when no row shows those lines. */
export function rowUnderComment(
	diff: MarkdownDiff,
	{ side, startLine, endLine, wholeFile }: ComposerPlace,
): MarkdownRow | undefined {
	if (wholeFile) return undefined;

	const lines = renderedLines(
		{ first: startLine, last: endLine },
		side === "Old" ? diff.beforeLineRewrite : diff.afterLineRewrite,
	);
	if (lines === null) return undefined;

	if (side === "Old") {
		return diff.rows.findLast((row) => overlaps(removedLines(row), lines));
	}

	// Unchanged context can sit between the last visible change and a changed
	// blank line, so it takes the comment only when the lines end inside it.
	return (
		diff.rows.findLast((row) => overlaps(addedLines(row), lines)) ??
		diff.rows.findLast(
			(row) =>
				row.kind === "unchanged" &&
				row.afterStart <= lines.last &&
				lines.last <= row.afterEnd,
		)
	);
}

function removedLines(row: MarkdownRow): LineSpan | null {
	if (row.kind === "removed") {
		return { first: row.beforeStart, last: row.beforeEnd };
	}
	if (row.kind === "changed") {
		return { first: row.beforeSpan[0], last: row.beforeSpan[1] };
	}

	return null;
}

function addedLines(row: MarkdownRow): LineSpan | null {
	if (row.kind !== "added" && row.kind !== "changed") return null;

	return { first: row.afterStart, last: row.afterEnd };
}

function overlaps(held: LineSpan | null, lines: LineSpan): boolean {
	return held !== null && held.first <= lines.last && lines.first <= held.last;
}

/** Where a file's own lines stand in the text that was rendered, whose front
 *  matter takes another number of lines. */
function renderedLines(
	{ first, last }: LineSpan,
	rewrite: SourceLineRewrite | undefined,
): LineSpan | null {
	if (!rewrite) return { first, last };
	if (rewrite.kind === "unsupported") return null;

	const { sourceLines, renderedLines: lines } = rewrite;
	return {
		first: first <= sourceLines ? 1 : first - sourceLines + lines,
		last: last <= sourceLines ? lines : last - sourceLines + lines,
	};
}
