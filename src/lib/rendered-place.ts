import type {
	DiffRow,
	MarkdownDiff,
	SourceLineRewrite,
} from "./command-replies.js";
import type { ComposerPlace } from "./diff-rows.js";
import type { LineSpan } from "./rendered-rows.js";

/** The row an open comment goes under, the last one its lines reach, or
 *  undefined when no row shows those lines. */
export function rowUnderComment(
	diff: MarkdownDiff,
	{
		side,
		startLine,
		endLine,
		wholeFile,
	}: ComposerPlace & { startLine: number },
): DiffRow | undefined {
	if (wholeFile) return undefined;

	const lines = renderedLines(
		{ start: startLine, end: endLine },
		side === "Old" ? diff.beforeLineRewrite : diff.afterLineRewrite,
	);
	if (lines === null) return undefined;

	if (side === "Old")
		return diff.rows.findLast((row) => overlaps(removedLines(row), lines));

	// Unchanged context can sit between the last visible change and a changed
	// blank line, so it takes the comment only when the lines end inside it.
	return (
		diff.rows.findLast((row) => overlaps(addedLines(row), lines)) ??
		diff.rows.findLast(
			(row) =>
				row.kind === "unchanged" &&
				row.afterStart <= lines.end &&
				lines.end <= row.afterEnd,
		)
	);
}

function removedLines(row: DiffRow): LineSpan | null {
	if (row.kind === "removed")
		return { start: row.beforeStart, end: row.beforeEnd };
	if (row.kind === "changed")
		return { start: row.beforeSpan[0], end: row.beforeSpan[1] };

	return null;
}

function addedLines(row: DiffRow): LineSpan | null {
	if (row.kind !== "added" && row.kind !== "changed") return null;

	return { start: row.afterStart, end: row.afterEnd };
}

function overlaps(held: LineSpan | null, lines: LineSpan): boolean {
	return held !== null && held.start <= lines.end && lines.start <= held.end;
}

/** Where a file's own lines stand in the text that was rendered, whose front
 *  matter takes another number of lines. */
function renderedLines(
	{ start, end }: LineSpan,
	rewrite: SourceLineRewrite | undefined,
): LineSpan | null {
	if (!rewrite) return { start, end };
	if (rewrite.kind === "unsupported") return null;

	const { sourceLines, renderedLines: lines } = rewrite;
	return {
		start: start <= sourceLines ? 1 : start - sourceLines + lines,
		end: end <= sourceLines ? lines : end - sourceLines + lines,
	};
}
