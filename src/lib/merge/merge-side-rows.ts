import { BAR_HEIGHT } from "../chrome-heights.js";
import type { MergeRegion, MergeSides } from "../command-replies.js";
import { pairedIndices } from "../files/line-pairs.js";
import { buildOffsets } from "../virtual-window.js";
import { MERGE_LINE_HEIGHT, mergeLineHeight } from "./merge-line-height.js";
import { pickKey } from "./merge-parser.js";

export const CONFLICT_HEADER_HEIGHT = BAR_HEIGHT + 1;

export type MergeSide = "ours" | "theirs";

/** What each side of a conflict is called: beside its lines, and in full. */
export const MERGE_SIDE_NAME = {
	ours: { short: "Current", long: "Current (Ours)" },
	theirs: { short: "Incoming", long: "Incoming (Theirs)" },
} as const;

export interface SideLine {
	text: string;
	lineNum: number;
	key: string;
}

export type MergeSideRow = {
	regionIdx: number;
	slot: number;
	conflictNum: number;
	ours?: SideLine;
	theirs?: SideLine;
	height: number;
} & (
	| { type: "gap"; hidden: number; hiddenBySide: Record<MergeSide, number> }
	| { type: "context" | "conflict-header" | "conflict-line" }
);

/** The rows the two sides draw, and where each region starts among them. The
 *  region lists end with one more entry, where the last region ends. */
export interface SideRows {
	readonly rows: readonly MergeSideRow[];
	/** The top of each row, and the bottom of the last. */
	readonly offsets: Float64Array;
	readonly regionRows: readonly number[];
	readonly regionTops: readonly number[];
	/** The folded part of each region that has one. */
	readonly gaps: ReadonlyMap<number, SideGap>;
}

/** A folded part, with how many rows its region still shows before and after
 *  it. */
export interface SideGap {
	readonly row: number;
	readonly head: number;
	readonly tail: number;
}

export interface SideRowsView {
	/** How many lines around a conflict stay when the rest is folded, or null
	 *  while nothing is. */
	readonly context: number | null;
	/** The regions that stay whole while the rest is folded. */
	readonly expanded: ReadonlySet<number>;
	readonly wrapColumns: number;
	/** The height of each line known to differ from its estimate. */
	readonly measured: ReadonlyMap<string, number>;
	readonly conflictPartners: MergeSides["conflict_partners"];
}

interface Fold {
	readonly head: number;
	readonly tail: number;
	readonly hidden: number;
}

interface RegionPlace {
	readonly regionIdx: number;
	readonly conflictNum: number;
	readonly firstLine: Readonly<Record<MergeSide, number>>;
}

const NO_LINE = -1;

export function buildMergeSideRows(
	regions: readonly MergeRegion[],
	view: SideRowsView,
): SideRows {
	const rows: MergeSideRow[] = [];
	const gaps = new Map<number, SideGap>();
	const regionRows = [0];
	let firstLine = { ours: 1, theirs: 1 };
	let conflictNum = 0;

	for (const [regionIdx, region] of regions.entries()) {
		const conflict = region.type === "conflict";
		if (conflict) conflictNum++;
		const place = { regionIdx, conflictNum, firstLine };
		const drawn = new RegionRows(region, place, view);
		const fold = foldOf(regions, regionIdx, view);

		if (conflict) {
			append(rows, drawn.conflict(view.conflictPartners?.[regionIdx]));
		} else if (fold) {
			const { head, tail } = fold;
			gaps.set(regionIdx, { row: rows.length + head, head, tail });
			append(rows, drawn.folded(fold));
		} else {
			append(rows, drawn.whole());
		}

		regionRows.push(rows.length);
		firstLine = {
			ours: firstLine.ours + region.oursLines.length,
			theirs: firstLine.theirs + region.theirsLines.length,
		};
	}

	const offsets = buildOffsets(rows.map((row) => row.height));
	const regionTops = regionRows.map((row) => offsets[row]);
	return { rows, offsets, regionRows, regionTops, gaps };
}

/** What is folded away of a region, or undefined for one that shows whole. */
function foldOf(
	regions: readonly MergeRegion[],
	regionIdx: number,
	{ context, expanded }: SideRowsView,
): Fold | undefined {
	if (context === null || expanded.has(regionIdx)) return undefined;

	const besideConflict = (neighbour: number) =>
		regions[neighbour]?.type === "conflict";
	const head = besideConflict(regionIdx - 1) ? context : 0;
	const tail = besideConflict(regionIdx + 1) ? context : 0;
	const hidden = slotsOf(regions[regionIdx]) - head - tail;
	return hidden > 0 ? { head, tail, hidden } : undefined;
}

function slotsOf({ oursLines, theirsLines }: MergeRegion): number {
	return Math.max(oursLines.length, theirsLines.length);
}

/** Adds rows one at a time, since a region can hold more of them than one call
 *  takes arguments. */
function append(rows: MergeSideRow[], more: Iterable<MergeSideRow>): void {
	for (const row of more) rows.push(row);
}

/** The rows of one region, with a line of each side on the same row. */
class RegionRows {
	readonly #lines: Readonly<Record<MergeSide, readonly string[]>>;
	readonly #slots: number;

	constructor(
		region: MergeRegion,
		private readonly place: RegionPlace,
		private readonly view: SideRowsView,
	) {
		this.#lines = { ours: region.oursLines, theirs: region.theirsLines };
		this.#slots = slotsOf(region);
	}

	*conflict(
		partners: readonly (number | null)[] | undefined,
	): Generator<MergeSideRow> {
		const { regionIdx, conflictNum } = this.place;
		yield {
			type: "conflict-header",
			regionIdx,
			slot: -1,
			conflictNum,
			height: CONFLICT_HEADER_HEIGHT,
		};
		if (!partners) {
			yield* this.#aligned("conflict-line", 0, this.#slots);
			return;
		}

		let slot = 0;
		const pairs = pairedIndices(partners, this.#lines.theirs.length);
		for (const [ours, theirs] of pairs)
			yield this.#row("conflict-line", slot++, { ours, theirs });
	}

	whole(): Generator<MergeSideRow> {
		return this.#aligned("context", 0, this.#slots);
	}

	*folded({ head, tail, hidden }: Fold): Generator<MergeSideRow> {
		yield* this.#aligned("context", 0, head);
		yield this.#gap(head, tail, hidden);
		yield* this.#lastLines(head, tail);
	}

	*#aligned(
		type: "context" | "conflict-line",
		from: number,
		to: number,
	): Generator<MergeSideRow> {
		for (let slot = from; slot < to; slot++)
			yield this.#row(type, slot, { ours: slot, theirs: slot });
	}

	#gap(head: number, tail: number, hidden: number): MergeSideRow {
		const { regionIdx, conflictNum } = this.place;
		const hiddenOf = (side: MergeSide) =>
			Math.max(0, this.#lines[side].length - head - tail);
		return {
			type: "gap",
			regionIdx,
			slot: head,
			conflictNum,
			hidden,
			hiddenBySide: { ours: hiddenOf("ours"), theirs: hiddenOf("theirs") },
			height: BAR_HEIGHT,
		};
	}

	/** Each side keeps its own last lines before a conflict, even when Git
	 *  merged an insertion on only one side of the gap. */
	*#lastLines(head: number, tail: number): Generator<MergeSideRow> {
		for (let fromEnd = tail; fromEnd > 0; fromEnd--) {
			const lineOf = (side: MergeSide) => {
				const index = this.#lines[side].length - fromEnd;
				return index < head ? NO_LINE : index;
			};
			yield this.#row("context", this.#slots - fromEnd, {
				ours: lineOf("ours"),
				theirs: lineOf("theirs"),
			});
		}
	}

	#row(
		type: "context" | "conflict-line",
		slot: number,
		lines: Readonly<Record<MergeSide, number>>,
	): MergeSideRow {
		const { regionIdx, conflictNum } = this.place;
		const ours = this.#line("ours", lines.ours);
		const theirs = this.#line("theirs", lines.theirs);
		const height = Math.max(this.#heightOf(ours), this.#heightOf(theirs));
		return { type, regionIdx, slot, conflictNum, ours, theirs, height };
	}

	#line(side: MergeSide, index: number): SideLine | undefined {
		const text = this.#lines[side][index];
		if (text === undefined) return undefined;

		return {
			text,
			lineNum: this.place.firstLine[side] + index,
			key: pickKey(side, this.place.regionIdx, index),
		};
	}

	#heightOf(line: SideLine | undefined): number {
		if (!line) return MERGE_LINE_HEIGHT;

		const { measured, wrapColumns } = this.view;
		return measured.get(line.key) ?? mergeLineHeight(line.text, wrapColumns);
	}
}
