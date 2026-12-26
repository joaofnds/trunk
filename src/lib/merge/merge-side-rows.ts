import { BAR_HEIGHT } from "../chrome-heights.js";
import type { MergeRegion, MergeSides } from "../command-replies.js";
import { pairedIndices } from "../files/line-pairs.js";
import { itemAt } from "../item-at.js";
import { buildOffsets } from "../virtual-window.js";
import { MERGE_LINE_HEIGHT, mergeLineHeight } from "./merge-line-height.js";
import {
	linesOf,
	type MergeSide,
	type SourceLine,
	sourceLineKey,
} from "./taken-lines.js";

export const CONFLICT_HEADER_HEIGHT = BAR_HEIGHT + 1;

export const MERGE_SIDE_NAME = {
	ours: { short: "Current", long: "Current (Ours)" },
	theirs: { short: "Incoming", long: "Incoming (Theirs)" },
} as const;

export interface SideLine extends SourceLine {
	readonly text: string;
	readonly lineNum: number;
	readonly key: string;
}

export type MergeSideRow = {
	readonly regionIdx: number;
	readonly slot: number;
	readonly conflictNum: number;
	readonly ours?: SideLine | undefined;
	readonly theirs?: SideLine | undefined;
	readonly height: number;
} & (
	| {
			readonly type: "gap";
			readonly hidden: number;
			readonly hiddenBySide: Readonly<Record<MergeSide, number>>;
	  }
	| { readonly type: "context" | "conflict-header" | "conflict-line" }
);

/** The region lists end with one more entry, where the last region ends. */
export interface SideRows {
	readonly rows: readonly MergeSideRow[];
	readonly offsets: Float64Array;
	readonly regionRows: readonly number[];
	readonly regionTops: readonly number[];
	readonly gaps: ReadonlyMap<number, SideGap>;
}

export interface SideGap {
	readonly row: number;
	readonly head: number;
	readonly tail: number;
}

export interface SideRowsView {
	readonly context: number | null;
	readonly expanded: ReadonlySet<number>;
	readonly wrapColumns: number;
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
	const regionTops = regionRows.map((row) => itemAt(offsets, row));
	return { rows, offsets, regionRows, regionTops, gaps };
}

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
	const hidden = slotsOf(itemAt(regions, regionIdx)) - head - tail;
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

class RegionRows {
	readonly #lines: Readonly<Record<MergeSide, readonly string[]>>;
	readonly #slots: number;

	constructor(
		region: MergeRegion,
		private readonly place: RegionPlace,
		private readonly view: SideRowsView,
	) {
		this.#lines = {
			ours: linesOf(region, "ours"),
			theirs: linesOf(region, "theirs"),
		};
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
		for (const [ours, theirs] of pairs) {
			yield this.#row("conflict-line", slot++, { ours, theirs });
		}
	}

	whole(): Generator<MergeSideRow> {
		return this.#aligned("context", 0, this.#slots);
	}

	*folded(fold: Fold): Generator<MergeSideRow> {
		yield* this.#aligned("context", 0, fold.head);
		yield this.#gap(fold);
		yield* this.#lastLines(fold);
	}

	*#aligned(
		type: "context" | "conflict-line",
		from: number,
		to: number,
	): Generator<MergeSideRow> {
		for (let slot = from; slot < to; slot++) {
			yield this.#row(type, slot, { ours: slot, theirs: slot });
		}
	}

	#gap({ head, tail, hidden }: Fold): MergeSideRow {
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
	*#lastLines({ head, tail }: Fold): Generator<MergeSideRow> {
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

		const line = { side, region: this.place.regionIdx, index };
		return {
			...line,
			text,
			lineNum: this.place.firstLine[side] + index,
			key: sourceLineKey(line),
		};
	}

	#heightOf(line: SideLine | undefined): number {
		if (!line) return MERGE_LINE_HEIGHT;

		const { measured, wrapColumns } = this.view;
		return measured.get(line.key) ?? mergeLineHeight(line.text, wrapColumns);
	}
}
