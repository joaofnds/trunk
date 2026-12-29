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
	readonly lineNumber: number;
	readonly key: string;
}

export type MergeSideRow = {
	readonly regionIndex: number;
	readonly slot: number;
	readonly conflictNumber: number;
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
	readonly partners: MergeSides["partners"];
}

interface Fold {
	readonly head: number;
	readonly tail: number;
	readonly hidden: number;
}

interface RegionPlace {
	readonly regionIndex: number;
	readonly conflictNumber: number;
	readonly firstLine: Readonly<Record<MergeSide, number>>;
}

type LinePair = readonly [ours: number, theirs: number];

export function buildMergeSideRows(
	regions: readonly MergeRegion[],
	view: SideRowsView,
): SideRows {
	const rows: MergeSideRow[] = [];
	const gaps = new Map<number, SideGap>();
	const regionRows = [0];
	let firstLine = { ours: 1, theirs: 1 };
	let conflictNumber = 0;

	for (const [regionIndex, region] of regions.entries()) {
		const conflict = region.type === "conflict";
		if (conflict) conflictNumber++;
		const place = {
			regionIndex,
			conflictNumber,
			firstLine,
		};
		const drawn = new RegionRows(region, place, view);
		const fold = foldOf(regions, view, { regionIndex, slots: drawn.slots });

		if (conflict) {
			append(rows, drawn.conflict());
		} else if (fold) {
			const { head, tail } = fold;
			gaps.set(regionIndex, { row: rows.length + head, head, tail });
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
	{ context, expanded }: SideRowsView,
	{
		regionIndex,
		slots,
	}: { readonly regionIndex: number; readonly slots: number },
): Fold | undefined {
	if (context === null || expanded.has(regionIndex)) return undefined;

	const besideConflict = (neighbour: number) =>
		regions[neighbour]?.type === "conflict";
	const head = besideConflict(regionIndex - 1) ? context : 0;
	const tail = besideConflict(regionIndex + 1) ? context : 0;
	const hidden = slots - head - tail;

	return hidden > 1 ? { head, tail, hidden } : undefined;
}

function pairsOf(
	{ oursLines, theirsLines }: MergeRegion,
	partners: readonly (number | null)[] | undefined,
): readonly LinePair[] {
	if (partners) return Array.from(pairedIndices(partners, theirsLines.length));

	const slots = Math.max(oursLines.length, theirsLines.length);

	return Array.from({ length: slots }, (_, slot) => [slot, slot]);
}

/** Adds rows one at a time, since a region can hold more of them than one call
 *  takes arguments. */
function append(rows: MergeSideRow[], more: Iterable<MergeSideRow>): void {
	for (const row of more) rows.push(row);
}

class RegionRows {
	readonly #lines: Readonly<Record<MergeSide, readonly string[]>>;
	readonly #pairs: readonly LinePair[];

	constructor(
		region: MergeRegion,
		private readonly place: RegionPlace,
		private readonly view: SideRowsView,
	) {
		this.#lines = {
			ours: linesOf(region, "ours"),
			theirs: linesOf(region, "theirs"),
		};
		this.#pairs = pairsOf(region, view.partners?.[place.regionIndex]);
	}

	get slots(): number {
		return this.#pairs.length;
	}

	*conflict(): Generator<MergeSideRow> {
		const { regionIndex, conflictNumber } = this.place;
		yield {
			type: "conflict-header",
			regionIndex,
			slot: -1,
			conflictNumber,
			height: CONFLICT_HEADER_HEIGHT,
		};
		yield* this.#between("conflict-line", 0, this.slots);
	}

	whole(): Generator<MergeSideRow> {
		return this.#between("context", 0, this.slots);
	}

	*folded(fold: Fold): Generator<MergeSideRow> {
		yield* this.#between("context", 0, fold.head);
		yield this.#gap(fold);
		yield* this.#between("context", this.slots - fold.tail, this.slots);
	}

	*#between(
		type: "context" | "conflict-line",
		from: number,
		to: number,
	): Generator<MergeSideRow> {
		for (let slot = from; slot < to; slot++) yield this.#row(type, slot);
	}

	#gap({ head, tail, hidden }: Fold): MergeSideRow {
		const { regionIndex, conflictNumber } = this.place;
		const folded = this.#pairs.slice(head, this.slots - tail);
		const linesIn = (side: MergeSide, at: 0 | 1) =>
			folded.filter((pair) => this.#lines[side][pair[at]] !== undefined).length;

		return {
			type: "gap",
			regionIndex,
			slot: head,
			conflictNumber,
			hidden,
			hiddenBySide: { ours: linesIn("ours", 0), theirs: linesIn("theirs", 1) },
			height: BAR_HEIGHT,
		};
	}

	#row(type: "context" | "conflict-line", slot: number): MergeSideRow {
		const { regionIndex, conflictNumber } = this.place;
		const pair = itemAt(this.#pairs, slot);
		const ours = this.#line("ours", pair[0]);
		const theirs = this.#line("theirs", pair[1]);
		const height = Math.max(this.#heightOf(ours), this.#heightOf(theirs));

		return { type, regionIndex, slot, conflictNumber, ours, theirs, height };
	}

	#line(side: MergeSide, index: number): SideLine | undefined {
		const text = this.#lines[side][index];
		if (text === undefined) return undefined;

		const line = { side, region: this.place.regionIndex, index };

		return {
			...line,
			text,
			lineNumber: this.place.firstLine[side] + index,
			key: sourceLineKey(line),
		};
	}

	#heightOf(line: SideLine | undefined): number {
		if (!line) return MERGE_LINE_HEIGHT;

		const { measured, wrapColumns } = this.view;

		return measured.get(line.key) ?? mergeLineHeight(line.text, wrapColumns);
	}
}
