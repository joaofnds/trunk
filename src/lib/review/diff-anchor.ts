import type {
	Anchor,
	DiffHunk,
	DiffLine,
	DiffStatus,
	FileDiff,
	Side,
} from "../command-replies.js";

export interface DiffAnchorResult {
	readonly anchor: Anchor;
	readonly cachedExcerpt: string;
}

/** A renamed file anchors to its new path, and a range of unchanged lines to
 *  the new side. */
export function resolveSide(
	status: DiffStatus,
	selected: readonly DiffLine[],
): Side {
	if (status === "Added") return "New";
	if (status === "Deleted") return "Old";
	if (status === "Renamed") return "New";

	const hasAdd = selected.some((l) => l.origin === "Add");
	if (hasAdd) return "New";
	const hasDelete = selected.some((l) => l.origin === "Delete");
	if (hasDelete) return "Old";
	return "New";
}

export function lineText(line: DiffLine): string {
	return line.content.endsWith("\n") ? line.content.slice(0, -1) : line.content;
}

function prefixLine(line: DiffLine): string {
	const content = lineText(line);
	if (line.origin === "Add") return `+${content}`;
	if (line.origin === "Delete") return `-${content}`;
	return ` ${content}`;
}

/** Includes Delete lines, so a pure-deletion hunk still resolves to the Old
 *  side. */
export function hunkSelectableIndices(hunk: DiffHunk): Set<number> {
	const indices = new Set<number>();
	hunk.lines.forEach((line, i) => {
		if (line.origin !== "Context") indices.add(i);
	});
	return indices;
}

export function sourceLineRange(side: Side, lines: readonly DiffLine[]) {
	const numbers = lines
		.map((line) => (side === "New" ? line.new_lineno : line.old_lineno))
		.filter((number): number is number => number !== null);
	return { start_line: Math.min(...numbers), end_line: Math.max(...numbers) };
}

export function buildDiffAnchor(
	commitOid: string,
	file: FileDiff,
	hunkIndex: number,
	selectedLineIndices: ReadonlySet<number>,
): DiffAnchorResult {
	const hunkLines = file.hunks[hunkIndex].lines;
	const selectedIndices = Array.from(selectedLineIndices).sort((a, b) => a - b);
	const selected = selectedIndices.map((i) => hunkLines[i]);

	const side = resolveSide(file.status, selected);

	const spanStart = selectedIndices[0];
	const spanEnd = selectedIndices[selectedIndices.length - 1];
	const cachedExcerpt = hunkLines
		.slice(spanStart, spanEnd + 1)
		.map(prefixLine)
		.join("\n");

	const anchor: Anchor = {
		commit_oid: commitOid,
		file_path: file.path,
		source: "Diff",
		side,
		...sourceLineRange(side, selected),
	};

	return { anchor, cachedExcerpt };
}
