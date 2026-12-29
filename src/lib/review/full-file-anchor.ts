import type { DiffLine, FileDiff, FileLines } from "../command-replies.js";
import { itemAt } from "../item-at.js";
import {
	type CapturedLines,
	lineText,
	sourceLineRange,
} from "./diff-anchor.js";

const GAP_MARKER = (count: number): string => `… ${count} lines unchanged …`;
const GAP_PATTERN = /^… (\d+) lines unchanged …$/;

export function gapLength(line: string): number | null {
	const match = GAP_PATTERN.exec(line);
	return match === null ? null : Number(match[1]);
}

/** Empty for a file that only lost lines, which has no new side to anchor
 *  to. */
export function fileSelectableIndices(file: FileDiff): Set<number> {
	const allLines: DiffLine[] = file.hunks.flatMap((h) => h.lines);
	const indices = new Set<number>();
	for (const [index, line] of allLines.entries()) {
		if (line.new_lineno !== null) indices.add(index);
	}

	return indices;
}

export function captureFullFileLines(
	file: FileDiff,
	selectedIndices: ReadonlySet<number>,
): CapturedLines {
	const allLines: DiffLine[] = file.hunks.flatMap((h) => h.lines);
	const orderedIndices = Array.from(selectedIndices).sort((a, b) => a - b);

	const survivors = orderedIndices.flatMap((index) => {
		const line = itemAt(allLines, index);
		return line.new_lineno === null ? [] : [{ line, number: line.new_lineno }];
	});

	const cachedExcerpt = buildExcerpt(survivors);

	const lines: FileLines = {
		file_path: file.path,
		source: "FullFile",
		side: "New",
		...sourceLineRange(
			"New",
			survivors.map(({ line }) => line),
		),
	};

	return { lines, cachedExcerpt };
}

interface NumberedLine {
	readonly line: DiffLine;
	readonly number: number;
}

function buildExcerpt(survivors: readonly NumberedLine[]): string {
	const parts: string[] = [];
	let previous: number | undefined;
	for (const { line, number } of survivors) {
		const skipped = previous === undefined ? 0 : number - previous - 1;
		if (skipped > 0) parts.push(GAP_MARKER(skipped));

		parts.push(lineText(line));
		previous = number;
	}

	return parts.join("\n");
}
