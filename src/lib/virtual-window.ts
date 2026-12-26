import { itemAt } from "./item-at.js";
import { partitionPoint } from "./partition-point.js";

interface VirtualWindow {
	/** First row index to render, inclusive. */
	readonly start: number;
	/** Last row index to render, exclusive. */
	readonly end: number;
	readonly offsetTop: number;
	readonly totalHeight: number;
}

/** Cumulative row tops. `offsets[i]` is the top of row `i`, so row `i` occupies
 *  `[offsets[i], offsets[i + 1])` and `offsets[n]` is the total height. */
export function buildOffsets(heights: ArrayLike<number>): Float64Array {
	const offsets = new Float64Array(heights.length + 1);

	let running = 0;
	for (let index = 0; index < heights.length; index++) {
		running += itemAt(heights, index);
		offsets[index + 1] = running;
	}

	return offsets;
}

/** The rows covering the viewport, derived rather than estimated: with exact
 *  heights there is nothing to measure afterwards and nothing to correct.
 *
 *  Overscan is pixels, never a row count. Rows here differ in height by an order
 *  of magnitude, so "8 rows" buys an unpredictable amount of runway and a fast
 *  drag outruns it. */
export function windowFor(
	offsets: Float64Array,
	{
		scrollTop,
		viewportHeight,
		overscanPx,
	}: {
		readonly scrollTop: number;
		readonly viewportHeight: number;
		readonly overscanPx: number;
	},
): VirtualWindow {
	const count = offsets.length - 1;
	if (count <= 0) {
		return { start: 0, end: 0, offsetTop: 0, totalHeight: 0 };
	}

	const totalHeight = itemAt(offsets, count);
	const runway = Math.max(0, overscanPx);
	const top = Math.max(0, scrollTop - runway);
	const bottom = Math.max(
		top,
		scrollTop + Math.max(0, viewportHeight) + runway,
	);

	const tops = offsets.subarray(0, count);
	const start = partitionPoint(tops, (rowTop) => rowTop <= top) - 1;
	const reached = partitionPoint(tops, (rowTop) => rowTop < bottom);
	const end = Math.max(start + 1, reached);

	return { start, end, offsetTop: itemAt(tops, start), totalHeight };
}

/** A run of consecutive rows, `start` inclusive and `end` exclusive. */
export interface RowRun {
	readonly start: number;
	readonly end: number;
}

export function mountedRuns(
	shown: RowRun,
	held: readonly number[],
	from: number,
	to: number,
): RowRun[] {
	const pieces = [shown, ...held.map((row) => ({ start: row, end: row + 1 }))]
		.map((run) => ({
			start: Math.max(from, run.start),
			end: Math.min(to, run.end),
		}))
		.filter((run) => run.start < run.end)
		.sort((a, b) => a.start - b.start);

	const runs: RowRun[] = [];
	for (const piece of pieces) {
		const last = runs.at(-1);
		if (last && piece.start <= last.end) {
			const end = Math.max(last.end, piece.end);
			runs[runs.length - 1] = { start: last.start, end };
		} else {
			runs.push(piece);
		}
	}

	return runs;
}

type RowOrGap =
	| { readonly kind: "row"; readonly key: string; readonly row: number }
	| { readonly kind: "gap"; readonly key: string; readonly height: number };

export function rowsAndGaps(
	runs: readonly RowRun[],
	top: number,
	offsets: ArrayLike<number>,
): RowOrGap[] {
	const result: RowOrGap[] = [];
	let reached = top;
	for (const run of runs) {
		if (run.start > reached) {
			result.push({
				kind: "gap",
				key: `gap:${run.start}`,
				height: itemAt(offsets, run.start) - itemAt(offsets, reached),
			});
		}
		for (let row = run.start; row < run.end; row++) {
			result.push({ kind: "row", key: `row:${row}`, row });
		}
		reached = run.end;
	}

	return result;
}
