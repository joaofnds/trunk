/**
 * The rows the diff views draw: a diff flattened into the one list a virtual
 * list renders.
 */

import type { DiffLine, Side, Thread } from "../command-replies.js";
import type { LineMarker } from "./line-marker.js";
import type { PairedRow } from "./line-pairs.js";

export type DiffRow =
	| {
			kind: "file-header";
			path: string;
			oldPath: string | null;
			collapsed: boolean;
	  }
	| { kind: "binary"; path: string; text: string }
	| { kind: "hunk-header"; path: string; hunkIndex: number; header: string }
	| {
			kind: "line";
			path: string;
			hunkIndex: number;
			lineIndex: number;
			flatIndex: number;
			line: DiffLine;
			/** Display columns the content occupies. */
			columns: number;
			marker: LineMarker | null;
	  }
	| {
			kind: "pair";
			path: string;
			hunkIndex: number;
			row: PairedRow;
			/** Display columns each side's content occupies. */
			leftColumns: number;
			rightColumns: number;
			markerLeft: LineMarker | null;
			markerRight: LineMarker | null;
	  }
	| CommentRow
	| { kind: "composer"; path: string; hunkIndex: number };

export interface CommentRow {
	kind: "comment";
	key: string;
	path: string;
	hunkIndex: number;
	lineIndex: number;
	flatIndex: number;
	threads: Thread[];
	attachedRanges?: ReadonlyMap<string, AttachedRange>;
}

/** The rows a thread's lines take up, from its first line to its comment. */
export interface AttachedRange {
	readonly thread: Thread;
	readonly side: Side;
	readonly startRow: number;
	readonly commentRow: number;
	/** Whether another thread's range shares any of these rows. */
	readonly overlaps: boolean;
}

export interface RangeEdge {
	readonly threadId: string;
	readonly side: Side;
	readonly start: boolean;
}

/** One hunk's place in the rendered document. The sequence is an ordinal one,
 *  not a per-file index: `[` and `]` step through every hunk of every rendered
 *  file in order, so a hunk-indexed array would collide across files. */
export interface HunkNavEntry {
	path: string;
	hunkIndex: number;
	/** The hunk's header row in hunk mode, its first line row in full mode. */
	rowIndex: number;
}

export interface DiffRowModel {
	rows: DiffRow[];
	/** The rows between a visible range’s first line and its comment. */
	rangeEdges: ReadonlyMap<number, RangeEdge>;
	/** Each drawn thread's range, by thread id. */
	rangeAttachments: ReadonlyMap<string, AttachedRange>;
	/** Every rendered hunk, in document order. */
	hunkNav: HunkNavEntry[];
	/** Digits of the largest line number, plus one. */
	gutterChars: number;
	/** Width of the thread-marker column, reserved on every line whether or not
	 *  a thread shows, so showing or hiding threads never moves the code. */
	markerChars: number;
	/** Widest content per column, in display columns. */
	columns: number[];
}

/** The numbers a line has on each side of the change. */
export interface LineNumbers {
	readonly oldLine: number | null;
	readonly newLine: number | null;
}

/** The numbers of the line a row draws, or null when it draws none. */
export function lineNumbersOf(row: DiffRow): LineNumbers | null {
	if (row.kind === "line") {
		return { oldLine: row.line.old_lineno, newLine: row.line.new_lineno };
	}
	if (row.kind === "pair") {
		return {
			oldLine: row.row.left?.line.old_lineno ?? null,
			newLine: row.row.right?.line.new_lineno ?? null,
		};
	}

	return null;
}
