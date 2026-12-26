import { itemAt } from "../item-at.js";
import { mapOffset } from "./merge-scroll.js";
import type { MergeSideRow, SideGap, SideRows } from "./merge-side-rows.js";
import type { MergeSide } from "./taken-lines.js";

export interface MergeScrollLayout {
	toOutput(side: MergeSide, y: number): number;
	toSide(y: number): number;
}

export interface RegionScroll extends MergeScrollLayout {
	readonly height: number;
}

export class RegionSource {
	readonly start: number;
	readonly end: number;
	readonly gap: SideGap | undefined;
	readonly #base: number;

	constructor(
		private readonly model: SideRows,
		index: number,
	) {
		this.start = itemAt(model.regionRows, index);
		this.end = itemAt(model.regionRows, index + 1);
		this.gap = model.gaps.get(index);
		this.#base = itemAt(model.regionTops, index);
	}

	row(index: number): MergeSideRow {
		return itemAt(this.model.rows, index);
	}

	top(row: number): number {
		return itemAt(this.model.offsets, row) - this.#base;
	}
}

export class ScrollMatches {
	readonly #from: number[] = [];
	readonly #to: number[] = [];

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
		const fromStart = itemAt(this.#from, last - 1);
		const fromEnd = itemAt(this.#from, last);
		const toStart = itemAt(this.#to, last - 1);
		const toEnd = itemAt(this.#to, last);

		return (
			(from - fromEnd) * (toEnd - toStart) ===
			(to - toEnd) * (fromEnd - fromStart)
		);
	}
}
