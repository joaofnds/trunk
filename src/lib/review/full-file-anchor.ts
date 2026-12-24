import type { Anchor, DiffLine, FileDiff } from "../command-replies.js";
import { lineText, sourceLineRange } from "./diff-anchor.js";

export interface FullFileAnchorResult {
	readonly anchor: Anchor;
	readonly cachedExcerpt: string;
}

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
	allLines.forEach((line, i) => {
		if (line.new_lineno !== null) indices.add(i);
	});
	return indices;
}

export function buildFullFileAnchor(
	commitOid: string,
	file: FileDiff,
	selectedIndices: ReadonlySet<number>,
): FullFileAnchorResult {
	const allLines: DiffLine[] = file.hunks.flatMap((h) => h.lines);
	const orderedIndices = Array.from(selectedIndices).sort((a, b) => a - b);

	// The removed lines carry no new-side number, so they leave both the range and the
	// excerpt.
	const survivors = orderedIndices
		.map((i) => allLines[i])
		.filter((l): l is DiffLine => l.new_lineno !== null);

	const cachedExcerpt = buildExcerpt(survivors);

	const anchor: Anchor = {
		commit_oid: commitOid,
		file_path: file.path,
		source: "FullFile",
		side: "New",
		...sourceLineRange("New", survivors),
	};

	return { anchor, cachedExcerpt };
}

function buildExcerpt(survivors: readonly DiffLine[]): string {
	const parts: string[] = [];

	for (let i = 0; i < survivors.length; i++) {
		const line = survivors[i];
		if (i > 0) {
			const prev = survivors[i - 1].new_lineno as number;
			const curr = line.new_lineno as number;
			const skipped = curr - prev - 1;
			if (skipped > 0) {
				parts.push(GAP_MARKER(skipped));
			}
		}
		parts.push(lineText(line));
	}

	return parts.join("\n");
}
