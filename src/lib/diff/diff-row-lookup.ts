import type { Side } from "../command-replies.js";
import type { LineNumbers } from "../files/shown-file.js";
import { itemAt } from "../item-at.js";
import { rangeOn } from "../review/comment-matching.js";
import { type DiffRow, type DiffRowModel, lineNumbersOf } from "./diff-rows.js";

/** Row, hunk and line indices do not carry over between layouts, since hunks
 *  and full file number them apart. */
export interface ReadingLine extends LineNumbers {
	readonly path: string;
}

export function readingLineAt(
	model: DiffRowModel,
	index: number,
): ReadingLine | null {
	for (let at = Math.max(0, index); at < model.rows.length; at++) {
		const numbers = lineNumbersOf(itemAt(model.rows, at));
		if (numbers) return { path: model.path, ...numbers };
	}

	return null;
}

export function rowIndexForReadingLine(
	model: DiffRowModel,
	reading: ReadingLine,
): number {
	if (reading.path !== model.path) return -1;

	const side = reading.newLine === null ? "oldLine" : "newLine";
	const line = reading[side];
	if (line === null) return -1;

	let last = -1;
	for (const [index, row] of model.rows.entries()) {
		const number = lineNumbersOf(row)?.[side] ?? null;
		if (number === null) continue;

		if (number >= line) return index;

		last = index;
	}

	return last;
}

export interface HunkLine {
	readonly hunkIndex: number;
	readonly lineIndex: number;
}

export function rowIndexForLine(
	{ hunkStarts, rows }: DiffRowModel,
	{ hunkIndex, lineIndex }: HunkLine,
): number {
	const start = hunkStarts.at(hunkIndex);
	if (start === undefined) return -1;

	for (let index = start; index < rows.length; index++) {
		const row = itemAt(rows, index);
		if (row.kind === "binary") break;

		if (row.hunkIndex !== hunkIndex) break;

		if (drawsLine(row, lineIndex)) return index;
	}

	return -1;
}

export interface ThreadStart {
	readonly side: Side;
	readonly startLine: number;
}

/** A thread on a line no hunk shows has no line to scroll to, so its comment
 *  row is the only place it is on screen. */
export function rowIndexForThread(
	{ rows }: DiffRowModel,
	{ side, startLine }: ThreadStart,
): number {
	return rows.findIndex(
		(row) =>
			row.kind === "comment" &&
			row.threads.some((thread) => rangeOn(thread, side)?.start === startLine),
	);
}

function drawsLine(row: DiffRow, lineIndex: number): boolean {
	if (row.kind === "line") return row.lineIndex === lineIndex;

	if (row.kind !== "pair") return false;

	const { left, right } = row.row;
	return left?.lineIndex === lineIndex || right?.lineIndex === lineIndex;
}
