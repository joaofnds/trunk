interface VirtualWindow {
	/** First row index to render, inclusive. */
	readonly start: number;
	/** Last row index to render, exclusive. */
	readonly end: number;
	/** Distance from the top of the content to the top of row `start`. */
	readonly offsetTop: number;
	readonly totalHeight: number;
}

/** Cumulative row tops. `offsets[i]` is the top of row `i`, so row `i` occupies
 *  `[offsets[i], offsets[i + 1])` and `offsets[n]` is the total height. */
export function buildOffsets(heights: ArrayLike<number>): Float64Array {
	const offsets = new Float64Array(heights.length + 1);

	let running = 0;
	for (let index = 0; index < heights.length; index++) {
		running += heights[index];
		offsets[index + 1] = running;
	}

	return offsets;
}

/** The largest index whose top satisfies the bound: `<= bound` locates the row
 *  containing a position, `< bound` locates the last row starting above one. A
 *  row whose top sits exactly on the viewport's bottom edge is not visible. */
function lastIndexWithin(
	offsets: Float64Array,
	bound: number,
	inclusive: boolean,
): number {
	let low = 0;
	let high = offsets.length - 1;

	while (low < high) {
		const mid = (low + high + 1) >> 1;
		const within = inclusive ? offsets[mid] <= bound : offsets[mid] < bound;
		if (within) low = mid;
		else high = mid - 1;
	}

	return low;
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

	const totalHeight = offsets[count];
	const runway = Math.max(0, overscanPx);
	const top = Math.max(0, scrollTop - runway);
	const bottom = Math.max(
		top,
		scrollTop + Math.max(0, viewportHeight) + runway,
	);

	const start = Math.min(count - 1, lastIndexWithin(offsets, top, true));
	const last = Math.min(count - 1, lastIndexWithin(offsets, bottom, false));
	const end = Math.min(count, Math.max(start + 1, last + 1));

	return { start, end, offsetTop: offsets[start], totalHeight };
}

/** A run of consecutive rows, `start` inclusive and `end` exclusive. */
export interface RowRun {
	readonly start: number;
	readonly end: number;
}

/** The runs of rows to mount from `from` to `to`, top to bottom: the window's,
 *  and each `held` row outside it, joined where they meet. */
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
		} else runs.push(piece);
	}

	return runs;
}

/** A row to draw, or the room of the rows left out between two of them. */
type RowOrGap =
	| { readonly kind: "row"; readonly key: string; readonly row: number }
	| { readonly kind: "gap"; readonly key: string; readonly height: number };

/** The rows of `runs` in order, each run after a gap as tall as the rows between
 *  it and what comes before it, counted from row `top`. */
export function rowsAndGaps(
	runs: readonly RowRun[],
	top: number,
	offsets: ArrayLike<number>,
): RowOrGap[] {
	const result: RowOrGap[] = [];
	let reached = top;
	for (const run of runs) {
		if (run.start > reached)
			result.push({
				kind: "gap",
				key: `gap:${run.start}`,
				height: offsets[run.start] - offsets[reached],
			});
		for (let row = run.start; row < run.end; row++)
			result.push({ kind: "row", key: `row:${row}`, row });
		reached = run.end;
	}

	return result;
}
