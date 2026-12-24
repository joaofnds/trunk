import type { DiffHunk, DiffLine, FileDiff } from "../command-replies.js";
import { isChange } from "./diff-line.js";

/** How many unchanged lines lie between hunk `index` and the one above it. */
export function gapAbove(file: FileDiff, index: number): number {
	const previous = file.hunks[index - 1];
	const end = previous ? startOf(previous) + previous.new_lines : 1;

	return Math.max(0, startOf(file.hunks[index]) - end);
}

/** The unchanged lines right above each hunk of `file`, read from the diff of
 *  the `whole` file, or null when that is of another version. The working tree
 *  can change between the two reads and Git gives it no id to compare, so every
 *  line both hold is compared too. */
export function gapsOf(
	file: FileDiff,
	{ whole }: { readonly whole: FileDiff },
): DiffLine[][] | null {
	if (!sameVersion(file, whole)) return null;

	const lines = whole.hunks.flatMap((hunk) => hunk.lines);
	const gaps: DiffLine[][] = [];
	let read = 0;
	for (const hunk of file.hunks) {
		const start = endOfContext(lines, { from: read, number: startOf(hunk) });
		const inWhole = lines.slice(start, start + hunk.lines.length);
		if (!reaches(lines, { from: read, to: start }, startOf(hunk))) return null;
		if (!sameLines(hunk.lines, inWhole)) return null;

		gaps.push(lines.slice(startOfRun(lines, { from: read, to: start }), start));
		read = start + hunk.lines.length;
	}

	return lines.slice(read).some(isChange) ? null : gaps;
}

/** `hunk` with `lines`, the unchanged ones right above it, as part of it. */
export function prepend(hunk: DiffHunk, lines: readonly DiffLine[]): DiffHunk {
	const first = lines[0];
	if (!first) return hunk;

	const oldStart = first.old_lineno ?? hunk.old_start;
	const newStart = first.new_lineno ?? hunk.new_start;
	const oldLines = hunk.old_lines + lines.length;
	const newLines = hunk.new_lines + lines.length;
	return {
		...hunk,
		// The function Git names after the ranges was found for the start the hunk
		// had, which can now be inside it.
		header: `@@ -${oldStart},${oldLines} +${newStart},${newLines} @@`,
		old_start: oldStart,
		new_start: newStart,
		old_lines: oldLines,
		new_lines: newLines,
		lines: [
			...lines,
			...hunk.lines.map((line) => movedDown(line, lines.length)),
		],
	};
}

/** A line of a hunk that `by` lines were put above, still paired with the same
 *  line. */
function movedDown(line: DiffLine, by: number): DiffLine {
	return line.pairing.kind === "partner"
		? { ...line, pairing: { ...line.pairing, line: line.pairing.line + by } }
		: line;
}

/** The number of the hunk's first line after the change. A hunk that leaves no
 *  line there names the one before it. */
function startOf(hunk: DiffHunk): number {
	return hunk.new_start + Number(hunk.new_lines === 0);
}

/** A stretch of lines by their places, `to` not included. */
interface Stretch {
	readonly from: number;
	readonly to: number;
}

/** Where the unchanged lines from `from` on that come before line `number`
 *  stop. */
function endOfContext(
	lines: readonly DiffLine[],
	{ from, number }: { readonly from: number; readonly number: number },
): number {
	let end = from;
	while (end < lines.length && isContextBefore(lines[end], number)) end++;

	return end;
}

function isContextBefore(line: DiffLine, number: number): boolean {
	return (
		line.origin === "Context" &&
		line.old_lineno !== null &&
		line.new_lineno !== null &&
		line.new_lineno < number
	);
}

/** Whether the stretch runs up to line `number`, or is empty. */
function reaches(
	lines: readonly DiffLine[],
	{ from, to }: Stretch,
	number: number,
): boolean {
	return from === to || lines[to - 1].new_lineno === number - 1;
}

/** Where the last run of consecutive lines in the stretch starts. Even the diff
 *  of a whole file leaves out the middle of a very long gap. */
function startOfRun(lines: readonly DiffLine[], { from, to }: Stretch): number {
	let start = to;
	while (
		start > from &&
		(start === to || follows(lines[start - 1], lines[start]))
	) {
		start--;
	}

	return start;
}

function follows(line: DiffLine, next: DiffLine): boolean {
	return line.new_lineno !== null && line.new_lineno + 1 === next.new_lineno;
}

function sameVersion(file: FileDiff, whole: FileDiff): boolean {
	return (
		whole.path === file.path &&
		whole.old_id === file.old_id &&
		whole.new_id === file.new_id
	);
}

function sameLines(
	lines: readonly DiffLine[],
	others: readonly DiffLine[],
): boolean {
	return (
		lines.length === others.length &&
		lines.every((line, i) => sameLine(line, others[i]))
	);
}

function sameLine(line: DiffLine, other: DiffLine): boolean {
	return (
		line.origin === other.origin &&
		line.old_lineno === other.old_lineno &&
		line.new_lineno === other.new_lineno &&
		line.content === other.content
	);
}
