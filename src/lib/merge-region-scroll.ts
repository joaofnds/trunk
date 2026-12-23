import { mapOffset } from "./merge-scroll.js";
import type {
	MergeSide,
	MergeSideRow,
	SideGap,
	SideRows,
} from "./merge-side-rows.js";

/** Which offset of the output shows what an offset of a side shows, and
 *  back. */
export interface MergeScrollLayout {
	toOutput(side: MergeSide, y: number): number;
	toSide(y: number): number;
}

/** The same within one region, from its top in each pane. */
export interface RegionScroll extends MergeScrollLayout {
	readonly height: number;
}

/** One region's rows in the sides, with tops from the region's own. */
export class RegionSource {
	readonly start: number;
	readonly end: number;
	readonly gap: SideGap | undefined;
	readonly #base: number;

	constructor(
		private readonly model: SideRows,
		index: number,
	) {
		this.start = model.regionRows[index];
		this.end = model.regionRows[index + 1];
		this.gap = model.gaps.get(index);
		this.#base = model.regionTops[index];
	}

	row(index: number): MergeSideRow {
		return this.model.rows[index];
	}

	top(row: number): number {
		return this.model.offsets[row] - this.#base;
	}
}

/** Offsets in one pane matched to offsets in another, which move in proportion
 *  between two matches. */
export class ScrollMatches {
	readonly #from: number[] = [];
	readonly #to: number[] = [];

	/** Consecutive short lines share one slope; a long file with the same
	 *  geometry in both panes only needs its first and last matches. */
	add(from: number, to: number): void {
		const last = this.#from.length - 1;
		if (this.#from[last] === from && this.#to[last] === to) return;

		if (last > 0 && this.#continues(last, from, to)) {
			this.#from[last] = from;
			this.#to[last] = to;
		} else {
			this.#from.push(from);
			this.#to.push(to);
		}
	}

	forward(y: number): number {
		return mapOffset(this.#from, this.#to, y);
	}

	back(y: number): number {
		return mapOffset(this.#to, this.#from, y);
	}

	#continues(last: number, from: number, to: number): boolean {
		const [fromStart, fromEnd] = [this.#from[last - 1], this.#from[last]];
		const [toStart, toEnd] = [this.#to[last - 1], this.#to[last]];
		return (
			(from - fromEnd) * (toEnd - toStart) ===
			(to - toEnd) * (fromEnd - fromStart)
		);
	}
}
