import { appendToList } from "../append-to-list.js";
import { buildOffsets } from "../virtual-window.js";
import { MERGE_LINE_HEIGHT, mergeLineHeight } from "./merge-line-height.js";
import {
	type RegionScroll,
	type RegionSource,
	ScrollMatches,
} from "./merge-region-scroll.js";

/** A row of the region and the output line that shows the same text. */
interface Match {
	readonly row: number;
	readonly line: number;
}

/** How the output scrolls with a region Git merged. */
export function contextScroll(
	source: RegionSource,
	lines: readonly string[],
	columns: number,
): RegionScroll {
	const { start, end, gap } = source;
	const tops =
		columns > 0
			? buildOffsets(lines.map((line) => mergeLineHeight(line, columns)))
			: null;
	const topOf = (line: number) =>
		tops ? tops[line] : line * MERGE_LINE_HEIGHT;
	const matches = new ScrollMatches();
	const match = ({ row, line }: Match) =>
		matches.add(source.top(row), topOf(line));

	const matchWithin = (
		rows: readonly [number, number],
		first: number,
		last: number,
	) => matchLines(source, rows, new OutputLines(lines, first, last), match);

	matches.add(0, 0);
	if (gap) {
		const head = Math.min(gap.head, lines.length);
		const tail = Math.max(head, lines.length - gap.tail);
		const after = gap.row + 1;
		matchWithin([start, gap.row], 0, head);
		match({ row: gap.row, line: head });
		match({ row: after, line: tail });
		matchWithin([after, end], tail, lines.length);
	} else {
		matchWithin([start, end], 0, lines.length);
	}
	match({ row: end, line: lines.length });

	return {
		height: topOf(lines.length),
		toOutput: (_, y) => matches.forward(y),
		toSide: (y) => matches.back(y),
	};
}

/** In a region Git merged automatically, a visible line can come from either
 *  side. Match in file order; the lines only one side has may be absent from
 *  Output or may have moved the matching line to another aligned row. */
function matchLines(
	source: RegionSource,
	[start, end]: readonly [number, number],
	output: OutputLines,
	match: (at: Match) => void,
): void {
	for (let row = start; row < end && !output.done; row++) {
		const { ours, theirs } = source.row(row);
		const line = output.take(ours?.text, theirs?.text);
		if (line === undefined) continue;

		match({ row, line });
		match({ row: row + 1, line: line + 1 });
	}
}

/** A stretch of the output's lines, read from the top once. */
class OutputLines {
	#next: number;
	#places: ReadonlyMap<string, readonly number[]> | undefined;

	constructor(
		private readonly lines: readonly string[],
		start: number,
		private readonly end: number,
	) {
		this.#next = start;
	}

	get done(): boolean {
		return this.#next >= this.end;
	}

	/** Moves past the first line left that reads as either text, and says which
	 *  it was. */
	take(...texts: readonly (string | undefined)[]): number | undefined {
		const line = texts.includes(this.lines[this.#next])
			? this.#next
			: Math.min(...texts.map((text) => this.#placeOf(text)));
		if (line >= this.end) return undefined;

		this.#next = line + 1;
		return line;
	}

	#placeOf(text: string | undefined): number {
		if (text === undefined) return this.end;

		this.#places ??= placesByText(this.lines, this.#next, this.end);
		const places = this.#places.get(text) ?? [];
		return places[firstAtLeast(places, this.#next)] ?? this.end;
	}
}

function placesByText(
	lines: readonly string[],
	start: number,
	end: number,
): Map<string, number[]> {
	const places = new Map<string, number[]>();
	for (let i = start; i < end; i++) appendToList(places, lines[i], i);

	return places;
}

function firstAtLeast(sorted: readonly number[], value: number): number {
	let low = 0;
	let high = sorted.length;
	while (low < high) {
		const middle = (low + high) >>> 1;
		if (sorted[middle] < value) low = middle + 1;
		else high = middle;
	}
	return low;
}
