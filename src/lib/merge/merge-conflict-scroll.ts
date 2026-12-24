import type { MergeRegion } from "../command-replies.js";
import { mergeLineHeight } from "./merge-line-height.js";
import { pickedConflictLines } from "./merge-parser.js";
import {
	type RegionScroll,
	type RegionSource,
	ScrollMatches,
} from "./merge-region-scroll.js";
import type { MergeSide, MergeSideRow } from "./merge-side-rows.js";

type ConflictRegion = Extract<MergeRegion, { readonly type: "conflict" }>;

interface OutputPlace {
	readonly top: number;
	readonly bottom: number;
}

/** Where the output shows each line taken from a conflict, in its order. */
export interface PickPlaces {
	readonly height: number;
	readonly byKey: ReadonlyMap<string, OutputPlace>;
}

export function placesOf(
	region: ConflictRegion,
	index: number,
	taken: ReadonlySet<string>,
	columns: number,
): PickPlaces {
	const byKey = new Map<string, OutputPlace>();
	let height = 0;
	for (const { key, text } of pickedConflictLines(region, index, taken)) {
		const top = height;
		height += mergeLineHeight(text, columns);
		byKey.set(key, { top, bottom: height });
	}
	return { height, byKey };
}

/** How the output scrolls with a conflict, whose output holds only the lines
 *  taken from it. */
export function conflictScroll(
	source: RegionSource,
	picks: PickPlaces,
): RegionScroll {
	const sides = {
		ours: sideMatches(source, picks, ["ours", "theirs"]),
		theirs: sideMatches(source, picks, ["theirs", "ours"]),
	};
	const reverse = outputMatches(source, picks);
	return {
		height: picks.height,
		toOutput: (side, y) => sides[side].forward(y),
		toSide: (y) => reverse.forward(y),
	};
}

/** Matches a side's rows to what was taken from them, reading the side's own
 *  line on a row before the other side's. */
function sideMatches(
	source: RegionSource,
	{ byKey, height }: PickPlaces,
	[own, other]: readonly [MergeSide, MergeSide],
): ScrollMatches {
	const matches = new ScrollMatches();
	const pickOf = (line: MergeSideRow[MergeSide]) => line && byKey.get(line.key);

	matches.add(0, 0);
	for (let index = source.start; index < source.end; index++) {
		const row = source.row(index);
		const pick = pickOf(row[own]) ?? pickOf(row[other]);
		if (!pick) continue;

		matches.add(source.top(index), pick.top);
		matches.add(source.top(index + 1), pick.bottom);
	}
	matches.add(source.top(source.end), height);

	return matches;
}

/** Output emits all Current picks before Incoming. Reading back may move up the
 *  source pane at that boundary, even to a second pick of the same row. */
function outputMatches(
	source: RegionSource,
	{ byKey }: PickPlaces,
): ScrollMatches {
	const rowOf = new Map<string, number>();
	for (let index = source.start; index < source.end; index++) {
		const { ours, theirs } = source.row(index);
		if (ours) rowOf.set(ours.key, index);
		if (theirs) rowOf.set(theirs.key, index);
	}

	const matches = new ScrollMatches();
	for (const [key, pick] of byKey) {
		const row = rowOf.get(key);
		if (row === undefined) continue;

		matches.add(pick.top, source.top(row));
		matches.add(pick.bottom, source.top(row + 1));
	}
	return matches;
}
