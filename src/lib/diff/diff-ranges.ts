import type { Side, Thread } from "../command-replies.js";
import { rangeOn } from "../review/comment-matching.js";
import {
	type AttachedRange,
	type CommentRow,
	type DiffRow,
	type DiffRowModel,
	lineNumbersOf,
	type RangeEdge,
} from "./diff-rows.js";
import { type LineMarker, markerFor } from "./line-marker.js";

/** Ties each thread over several lines to the rows that draw them, where they
 *  are all on show. Its lines get an edge in place of the marker on the first,
 *  unless another thread's lines overlap them. */
export function attachRanges(model: DiffRowModel): DiffRowModel {
	const ranges = withOverlaps(drawnRanges(model.rows));
	if (ranges.length === 0) return model;

	const rangeAttachments = new Map(
		ranges.map((range) => [range.thread.id, range]),
	);
	const startRows = new Set(ranges.map((range) => range.startRow));

	return {
		...model,
		rows: model.rows.map((row, index) => {
			if (row.kind === "comment") return withRanges(row, rangeAttachments);

			return startRows.has(index)
				? withoutMarkersOf(row, rangeAttachments)
				: row;
		}),
		rangeAttachments,
		rangeEdges: edgesOf(ranges, model.rows),
	};
}

/** The edge a row carries: the active thread's where its range covers the row,
 *  or else the one drawn at rest. */
export function rangeEdgeAt(
	model: DiffRowModel,
	index: number,
	activeThreadId: string | null,
): RangeEdge | undefined {
	const range =
		activeThreadId === null
			? undefined
			: model.rangeAttachments.get(activeThreadId);
	const active = range && edgeFor(range, model.rows[index], index);

	return active ?? model.rangeEdges.get(index);
}

function drawnRanges(rows: readonly DiffRow[]): AttachedRange[] {
	return rows
		.flatMap((row, index) =>
			row.kind === "comment"
				? row.threads.map((thread) => drawnRange(rows, index, thread))
				: [],
		)
		.filter((range) => range !== null)
		.sort((left, right) => left.startRow - right.startRow);
}

/** The rows from a thread's first line down to its comment, or null when the
 *  thread has one line or the diff leaves one of its lines out. */
function drawnRange(
	rows: readonly DiffRow[],
	commentRow: number,
	thread: Thread,
): AttachedRange | null {
	const place = placeOf(thread);
	if (thread.stale || !place || place.start >= place.end) return null;

	const { side, start, end } = place;
	let expected = end;
	for (let index = commentRow - 1; index >= 0; index--) {
		const row = rows[index];
		if (row.path !== rows[commentRow].path) return null;

		const numbers = lineNumbersOf(row);
		const line = side === "Old" ? numbers?.oldLine : numbers?.newLine;
		if (line == null) continue;
		if (line !== expected) return null;
		if (line === start) {
			return { thread, side, startRow: index, commentRow, overlaps: false };
		}

		expected--;
	}

	return null;
}

function placeOf(
	thread: Thread,
): { side: Side; start: number; end: number } | null {
	const old = rangeOn(thread, "Old");
	if (old) return { side: "Old", ...old };

	const range = rangeOn(thread, "New");
	return range && { side: "New", ...range };
}

/** Marks the ranges that share a row, given in the order they start. */
function withOverlaps(ranges: readonly AttachedRange[]): AttachedRange[] {
	const overlapping = new Set<AttachedRange>();
	// The range that ends furthest down is the one the next can still reach,
	// whichever side of a split view either is on.
	let furthest = ranges[0];
	for (const range of ranges.slice(1)) {
		if (range.startRow < furthest.commentRow) {
			overlapping.add(range).add(furthest);
		}
		if (range.commentRow > furthest.commentRow) furthest = range;
	}

	return ranges.map((range) => ({
		...range,
		overlaps: overlapping.has(range),
	}));
}

function edgesOf(
	ranges: readonly AttachedRange[],
	rows: readonly DiffRow[],
): Map<number, RangeEdge> {
	const edges = new Map<number, RangeEdge>();
	for (const range of ranges) {
		if (range.overlaps) continue;

		for (let index = range.startRow; index < range.commentRow; index++) {
			const edge = edgeFor(range, rows[index], index);
			if (edge) edges.set(index, edge);
		}
	}

	return edges;
}

function edgeFor(
	range: AttachedRange,
	row: DiffRow,
	index: number,
): RangeEdge | undefined {
	if (index < range.startRow || index >= range.commentRow) return undefined;
	if (!lineNumbersOf(row)) return undefined;

	return {
		threadId: range.thread.id,
		side: range.side,
		start: index === range.startRow,
	};
}

type RangesByThread = ReadonlyMap<string, AttachedRange>;

function withRanges(row: CommentRow, ranges: RangesByThread): CommentRow {
	const attached = row.threads.flatMap((thread) => {
		const range = ranges.get(thread.id);
		return range ? [[thread.id, range] as const] : [];
	});

	return attached.length > 0
		? { ...row, attachedRanges: new Map(attached) }
		: row;
}

/** Drops from a row's markers the threads an edge already shows. */
function withoutMarkersOf(row: DiffRow, ranges: RangesByThread): DiffRow {
	const unshown = (marker: LineMarker | null) =>
		marker &&
		markerFor(marker.threads.filter((thread) => !ranges.has(thread.id)));

	if (row.kind === "line") return { ...row, marker: unshown(row.marker) };
	if (row.kind === "pair") {
		return {
			...row,
			markerLeft: unshown(row.markerLeft),
			markerRight: unshown(row.markerRight),
		};
	}

	return row;
}
