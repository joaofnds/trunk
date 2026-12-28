import type { DiffLine, Side, Thread } from "../command-replies.js";
import type { PairedRow } from "../files/line-pairs.js";
import type { LineNumbers } from "../files/shown-file.js";
import type { LineMarker } from "./line-marker.js";

export type DiffRow =
	| {
			readonly kind: "hunk-header";
			readonly hunkIndex: number;
			readonly header: string;
	  }
	| {
			readonly kind: "line";
			readonly hunkIndex: number;
			readonly lineIndex: number;
			readonly flatIndex: number;
			readonly line: DiffLine;
			readonly columns: number;
			readonly marker: LineMarker | null;
			readonly endingNote: string | null;
	  }
	| {
			readonly kind: "pair";
			readonly hunkIndex: number;
			readonly row: PairedRow;
			readonly leftColumns: number;
			readonly rightColumns: number;
			readonly markerLeft: LineMarker | null;
			readonly markerRight: LineMarker | null;
			readonly leftEndingNote: string | null;
			readonly rightEndingNote: string | null;
	  }
	| CommentRow
	| {
			readonly kind: "composer";
			readonly hunkIndex: number;
	  };

export interface CommentRow {
	readonly kind: "comment";
	readonly key: string;
	readonly hunkIndex: number;
	readonly lineIndex: number;
	readonly flatIndex: number;
	readonly threads: readonly Thread[];
	readonly attachedRanges?: ReadonlyMap<string, AttachedRange>;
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

export interface DiffRowModel {
	readonly path: string;
	readonly rows: readonly DiffRow[];
	readonly rangeEdges: ReadonlyMap<number, RangeEdge>;
	readonly rangeAttachments: ReadonlyMap<string, AttachedRange>;
	readonly hunkStarts: readonly number[];
	readonly gutterChars: number;
	/** Reserved on every line whether or not a thread shows, so showing or
	 *  hiding threads never moves the code. */
	readonly markerChars: number;
	readonly columns: readonly number[];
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
