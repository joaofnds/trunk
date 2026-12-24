import type { Side } from "../command-replies.js";
import type { LineNumbers } from "../files/shown-file.js";
import { rangeOn } from "../review/comment-matching.js";
import { type DiffRow, type DiffRowModel, lineNumbersOf } from "./diff-rows.js";

/** Where a reader is in a diff, in terms every layout and content mode shares:
 *  the file, and the old and new numbers of the line at the top. Row, hunk and
 *  line indices do not carry over, since hunks and full file number them apart. */
export interface ReadingLine extends LineNumbers {
	readonly path: string;
}

/** The first line at or after `index`, or null when no line follows it. */
export function readingLineAt(
	model: DiffRowModel,
	index: number,
): ReadingLine | null {
	for (let at = Math.max(0, index); at < model.rows.length; at++) {
		const row = model.rows[at];
		const numbers = lineNumbersOf(row);
		if (numbers) return { path: row.path, ...numbers };
	}

	return null;
}

/** The matching line or the next displayed line on the same file and side.
 *  When the reading line is past the displayed tail, use the last line on
 *  that side. A removed line is matched on the old side. */
export function rowIndexForReadingLine(
	model: DiffRowModel,
	reading: ReadingLine,
): number {
	const side = reading.newLine === null ? "oldLine" : "newLine";
	const line = reading[side];
	if (line === null) return -1;

	let last = -1;
	for (const [index, row] of model.rows.entries()) {
		if (row.path !== reading.path) continue;

		const number = lineNumbersOf(row)?.[side] ?? null;
		if (number === null) continue;
		if (number >= line) return index;

		last = index;
	}

	return last;
}

/** One line of a hunk, by its index among the hunk's lines. */
export interface HunkLine {
	readonly path: string;
	readonly hunkIndex: number;
	readonly lineIndex: number;
}

/** The row that draws one line of one hunk, or -1 when none does, as in a
 *  collapsed file. */
export function rowIndexForLine(
	{ hunkNav, rows }: DiffRowModel,
	{ path, hunkIndex, lineIndex }: HunkLine,
): number {
	const nav = hunkNav.find(
		(entry) => entry.path === path && entry.hunkIndex === hunkIndex,
	);
	if (!nav) return -1;

	for (let index = nav.rowIndex; index < rows.length; index++) {
		const row = rows[index];
		if (row.kind === "file-header" || row.kind === "binary") break;
		if (row.path !== path || row.hunkIndex !== hunkIndex) break;
		if (drawsLine(row, lineIndex)) return index;
	}

	return -1;
}

export interface ThreadStart {
	readonly path: string;
	readonly side: Side;
	readonly startLine: number;
}

/** The comment row drawing a thread that starts on that line, or -1 when no row
 *  draws one. A thread on a line no hunk shows has no line to scroll to, so its
 *  comment row is the only place it is on screen. */
export function rowIndexForThread(
	{ rows }: DiffRowModel,
	{ path, side, startLine }: ThreadStart,
): number {
	return rows.findIndex(
		(row) =>
			row.kind === "comment" &&
			row.path === path &&
			row.threads.some((thread) => rangeOn(thread, side)?.start === startLine),
	);
}

function drawsLine(row: DiffRow, lineIndex: number): boolean {
	if (row.kind === "line") return row.lineIndex === lineIndex;
	if (row.kind !== "pair") return false;

	const { left, right } = row.row;
	return left?.lineIndex === lineIndex || right?.lineIndex === lineIndex;
}
