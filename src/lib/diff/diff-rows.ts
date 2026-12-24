import type { DiffLine, Side, Thread } from "../command-replies.js";
import type { PairedRow } from "../files/line-pairs.js";
import type { LineNumbers } from "../files/shown-file.js";
import type { LineMarker } from "./line-marker.js";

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
			columns: number;
			marker: LineMarker | null;
	  }
	| {
			kind: "pair";
			path: string;
			hunkIndex: number;
			row: PairedRow;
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

export interface AttachedRange {
	readonly thread: Thread;
	readonly side: Side;
	readonly startRow: number;
	readonly commentRow: number;
	readonly overlaps: boolean;
}

export interface RangeEdge {
	readonly threadId: string;
	readonly side: Side;
	readonly start: boolean;
}

/** `[` and `]` step through every hunk of every rendered file in order, so a
 *  hunk-indexed array would collide across files. */
export interface HunkNavEntry {
	path: string;
	hunkIndex: number;
	rowIndex: number;
}

export interface DiffRowModel {
	rows: DiffRow[];
	rangeEdges: ReadonlyMap<number, RangeEdge>;
	rangeAttachments: ReadonlyMap<string, AttachedRange>;
	hunkNav: HunkNavEntry[];
	gutterChars: number;
	/** Reserved on every line whether or not a thread shows, so showing or
	 *  hiding threads never moves the code. */
	markerChars: number;
	columns: number[];
}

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
