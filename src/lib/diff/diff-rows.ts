import type { DiffLine, Side, Thread } from "../command-replies.js";
import type { PairedRow } from "../files/line-pairs.js";
import type { LineNumbers } from "../files/shown-file.js";
import type { LineMarker } from "./line-marker.js";

export type DiffRow =
	| {
			readonly kind: "file-header";
			readonly path: string;
			readonly oldPath: string | null;
			readonly collapsed: boolean;
	  }
	| { readonly kind: "binary"; readonly path: string; readonly text: string }
	| {
			readonly kind: "hunk-header";
			readonly path: string;
			readonly hunkIndex: number;
			readonly header: string;
	  }
	| {
			readonly kind: "line";
			readonly path: string;
			readonly hunkIndex: number;
			readonly lineIndex: number;
			readonly flatIndex: number;
			readonly line: DiffLine;
			readonly columns: number;
			readonly marker: LineMarker | null;
	  }
	| {
			readonly kind: "pair";
			readonly path: string;
			readonly hunkIndex: number;
			readonly row: PairedRow;
			readonly leftColumns: number;
			readonly rightColumns: number;
			readonly markerLeft: LineMarker | null;
			readonly markerRight: LineMarker | null;
	  }
	| CommentRow
	| {
			readonly kind: "composer";
			readonly path: string;
			readonly hunkIndex: number;
	  };

export interface CommentRow {
	readonly kind: "comment";
	readonly key: string;
	readonly path: string;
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

/** `[` and `]` step through every hunk of every rendered file in order, so a
 *  hunk-indexed array would collide across files. */
export interface HunkNavEntry {
	readonly path: string;
	readonly hunkIndex: number;
	readonly rowIndex: number;
}

export interface DiffRowModel {
	readonly rows: readonly DiffRow[];
	readonly rangeEdges: ReadonlyMap<number, RangeEdge>;
	readonly rangeAttachments: ReadonlyMap<string, AttachedRange>;
	readonly hunkNav: readonly HunkNavEntry[];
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
