import type { MergeRegion } from "../command-replies.js";
import { itemAt } from "../item-at.js";

export type MergeSide = "ours" | "theirs";

/** One line of one side of a region, counted from the first of them. */
export interface SourceLine {
	readonly side: MergeSide;
	readonly region: number;
	readonly index: number;
}

export function sourceLineKey({ side, region, index }: SourceLine): string {
	return `${side}-${region}-${index}`;
}

export function linesOf(
	region: MergeRegion,
	side: MergeSide,
): readonly string[] {
	return side === "ours" ? region.oursLines : region.theirsLines;
}

export function getConflictIndices(regions: readonly MergeRegion[]): number[] {
	return regions
		.map((r, i) => (r.type === "conflict" ? i : -1))
		.filter((i) => i !== -1);
}

/** The lines the output takes from the two sides of a file's conflicts. */
export class TakenLines {
	static readonly NONE = new TakenLines(new Set());

	private constructor(private readonly keys: ReadonlySet<string>) {}

	static of(lines: readonly SourceLine[]): TakenLines {
		return TakenLines.NONE.#with(lines);
	}

	static allOf(side: MergeSide, regions: readonly MergeRegion[]): TakenLines {
		return TakenLines.of(
			getConflictIndices(regions).flatMap((i) => choicesOf(side, i, regions)),
		);
	}

	get none(): boolean {
		return this.keys.size === 0;
	}

	has(line: SourceLine): boolean {
		return this.keys.has(sourceLineKey(line));
	}

	/** Takes the pressed line, or puts it back, and the lines from `from` to it
	 *  with it when both are of one side of one conflict. */
	toggleLine(pressed: SourceLine, from: SourceLine): TakenLines {
		const run = runTo(pressed, from);
		return this.has(pressed) ? this.#without(run) : this.#with(run);
	}

	toggleSide(
		side: MergeSide,
		region: number,
		regions: readonly MergeRegion[],
	): TakenLines {
		const choices = choicesOf(side, region, regions);
		const all = choices.every((line) => this.has(line));
		return all ? this.#without(choices) : this.#with(choices);
	}

	takeBoth(region: number, regions: readonly MergeRegion[]): TakenLines {
		return this.#with([
			...choicesOf("ours", region, regions),
			...choicesOf("theirs", region, regions),
		]);
	}

	progress(
		side: MergeSide,
		region: number,
		regions: readonly MergeRegion[],
	): { taken: number; total: number } {
		const choices = choicesOf(side, region, regions);
		const taken = choices.filter((line) => this.has(line));
		return { taken: taken.length, total: choices.length };
	}

	resolves(region: number, regions: readonly MergeRegion[]): boolean {
		return (["ours", "theirs"] as const).some((side) =>
			choicesOf(side, region, regions).some((line) => this.has(line)),
		);
	}

	#with(lines: readonly SourceLine[]): TakenLines {
		return new TakenLines(new Set([...this.keys, ...lines.map(sourceLineKey)]));
	}

	#without(lines: readonly SourceLine[]): TakenLines {
		const keys = new Set(this.keys);
		for (const line of lines) keys.delete(sourceLineKey(line));
		return new TakenLines(keys);
	}
}

/** What the output can take from one side of a conflict. A side that deleted
 *  the lines offers one choice, its deletion, so that taking it is recorded. */
function choicesOf(
	side: MergeSide,
	region: number,
	regions: readonly MergeRegion[],
): SourceLine[] {
	const lines = linesOf(itemAt(regions, region), side);
	return Array.from({ length: Math.max(lines.length, 1) }, (_, index) => ({
		side,
		region,
		index,
	}));
}

function runTo(pressed: SourceLine, from: SourceLine): SourceLine[] {
	const { side, region } = pressed;
	if (side !== from.side || region !== from.region) return [pressed];

	const first = Math.min(from.index, pressed.index);
	const last = Math.max(from.index, pressed.index);
	return Array.from({ length: last - first + 1 }, (_, i) => ({
		side,
		region,
		index: first + i,
	}));
}
