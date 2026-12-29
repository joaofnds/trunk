import type {
	Change,
	DiffHunk,
	DiffLine,
	FileDiff,
	FileLines,
	Side,
} from "../command-replies.js";
import { itemAt, lastItem } from "../item-at.js";

export interface CapturedLines {
	readonly lines: FileLines;
	readonly cachedExcerpt: string;
}

export function resolveSide(
	status: Change | null,
	selected: readonly DiffLine[],
): Side {
	if (status === "New" || status === "Renamed") return "New";

	if (status === "Deleted") return "Old";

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
	for (const [index, line] of hunk.lines.entries()) {
		if (line.origin !== "Context") indices.add(index);
	}

	return indices;
}

export function sourceLineRange(side: Side, lines: readonly DiffLine[]) {
	const numbers = lines
		.map((line) => (side === "New" ? line.new_lineno : line.old_lineno))
		.filter((number): number is number => number !== null);
	return { start_line: Math.min(...numbers), end_line: Math.max(...numbers) };
}

export function captureDiffLines(
	file: FileDiff,
	hunkIndex: number,
	selectedLineIndices: ReadonlySet<number>,
): CapturedLines {
	const hunkLines = itemAt(file.hunks, hunkIndex).lines;
	const selectedIndices = Array.from(selectedLineIndices).sort((a, b) => a - b);
	const selected = selectedIndices.map((i) => itemAt(hunkLines, i));

	const side = resolveSide(file.status, selected);

	const cachedExcerpt = hunkLines
		.slice(itemAt(selectedIndices, 0), lastItem(selectedIndices) + 1)
		.map(prefixLine)
		.join("\n");

	const lines: FileLines = {
		file_path: file.path,
		source: "Diff",
		side,
		...sourceLineRange(side, selected),
	};

	return { lines, cachedExcerpt };
}
