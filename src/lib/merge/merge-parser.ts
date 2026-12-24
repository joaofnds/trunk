import type { MergeRegion } from "../command-replies.js";

export function pickKey(
	side: string,
	region: number,
	line: number | "none",
): string {
	return `${side}-${region}-${line}`;
}

export function* pickedConflictLines(
	region: Extract<MergeRegion, { type: "conflict" }>,
	index: number,
	taken: ReadonlySet<string>,
) {
	for (const side of ["ours", "theirs"] as const) {
		const lines = side === "ours" ? region.oursLines : region.theirsLines;
		for (let i = 0; i < lines.length; i++) {
			const key = pickKey(side, index, i);
			if (taken.has(key)) yield { key, side, text: lines[i] };
		}
	}
}

/**
 * The merged output's lines, one list per region: the text git merged, and for
 * a conflict the lines taken from it, the current side's before the incoming.
 */
export function outputRegions(
	regions: readonly MergeRegion[],
	takenLines: ReadonlySet<string>,
): (readonly string[])[] {
	return regions.map((region, i) => {
		if (region.type === "merged") return region.mergedLines;
		return Array.from(
			pickedConflictLines(region, i, takenLines),
			(line) => line.text,
		);
	});
}

/** The line ending most of the file's lines carry, which typed output is saved
 *  with because a textarea hands back every line ending as a bare newline. */
export function lineEndingOf(regions: readonly MergeRegion[]): "\r\n" | "\n" {
	const broken = (["oursLines", "theirsLines"] as const).flatMap((side) =>
		brokenLines(regions, side),
	);
	const crlf = broken.filter((line) => line.endsWith("\r")).length;

	return crlf * 2 > broken.length ? "\r\n" : "\n";
}

/** The lines of one side of the file that a line ending follows, which is every
 *  one but the last. */
function brokenLines(
	regions: readonly MergeRegion[],
	side: "oursLines" | "theirsLines",
): string[] {
	return regions
		.flatMap((region) =>
			region.type === "merged" ? region.mergedLines : region[side],
		)
		.slice(0, -1);
}

/** The merged output text from regions and selection state. */
export function computeOutput(
	regions: readonly MergeRegion[],
	takenLines: ReadonlySet<string>,
): string {
	return outputRegions(regions, takenLines).flat().join("\n");
}

/**
 * The selection keys of one side of a conflict: one per line, or a single
 * "{side}-{regionIdx}-none" key for a side that deleted the lines, so taking
 * the deletion is a choice the selection records.
 */
function sideKeys(
	side: "ours" | "theirs",
	regionIdx: number,
	regions: readonly MergeRegion[],
): string[] {
	const region = regions[regionIdx];
	const lines = side === "ours" ? region.oursLines : region.theirsLines;
	if (lines.length === 0) return [pickKey(side, regionIdx, "none")];
	return lines.map((_, j) => pickKey(side, regionIdx, j));
}

/** The keys of every line one side holds in the conflicts. */
export function takeAll(
	side: "ours" | "theirs",
	regions: readonly MergeRegion[],
): Set<string> {
	return new Set(
		getConflictIndices(regions).flatMap((i) => sideKeys(side, i, regions)),
	);
}

/** How many conflicts have nothing taken from either side. */
export function countUnresolved(
	regions: readonly MergeRegion[],
	takenLines: ReadonlySet<string>,
): number {
	return getConflictIndices(regions).filter((i) =>
		isUnresolved(i, regions, takenLines),
	).length;
}

export function isUnresolved(
	regionIdx: number,
	regions: readonly MergeRegion[],
	takenLines: ReadonlySet<string>,
): boolean {
	return ![
		...sideKeys("ours", regionIdx, regions),
		...sideKeys("theirs", regionIdx, regions),
	].some((key) => takenLines.has(key));
}

/**
 * Toggle all lines from one side of a conflict region.
 *
 * If ALL lines from that side in that region are already taken,
 * remove them all (untoggle). Otherwise add them all (toggle on).
 * Returns a new Set (immutable update).
 */
export function toggleHunk(
	side: "ours" | "theirs",
	regionIdx: number,
	regions: readonly MergeRegion[],
	takenLines: ReadonlySet<string>,
): Set<string> {
	const keys = sideKeys(side, regionIdx, regions);

	const allTaken = keys.every((k) => takenLines.has(k));
	const result = new Set(takenLines);

	if (allTaken) {
		// Remove all
		for (const k of keys) {
			result.delete(k);
		}
	} else {
		// Add all
		for (const k of keys) {
			result.add(k);
		}
	}

	return result;
}

/** How many of one side's selection keys in a conflict are taken. */
export function sideProgress(
	side: "ours" | "theirs",
	regionIdx: number,
	regions: readonly MergeRegion[],
	takenLines: ReadonlySet<string>,
): { taken: number; total: number } {
	const keys = sideKeys(side, regionIdx, regions);
	return {
		taken: keys.filter((key) => takenLines.has(key)).length,
		total: keys.length,
	};
}

/** Take every line of both sides of a conflict, which the output writes with
 *  the current side's lines first. Returns a new Set. */
export function takeBoth(
	regionIdx: number,
	regions: readonly MergeRegion[],
	takenLines: ReadonlySet<string>,
): Set<string> {
	return new Set([
		...takenLines,
		...sideKeys("ours", regionIdx, regions),
		...sideKeys("theirs", regionIdx, regions),
	]);
}

export type OutputSource = "ours" | "theirs" | null;

/** Where an unresolved conflict sits in the output: before output line `line`
 *  (zero-based), which is one past the last line when it ends the file. */
export interface OutputSeam {
	readonly region: number;
	readonly line: number;
}

/**
 * The side each output line was taken from, null for text git merged, and a
 * seam for each conflict nothing is taken from, which writes no line.
 */
export function outputLayout(
	regions: readonly MergeRegion[],
	takenLines: ReadonlySet<string>,
): { sources: OutputSource[]; seams: OutputSeam[] } {
	const sources: OutputSource[] = [];
	const seams: OutputSeam[] = [];
	regions.forEach((region, i) => {
		if (region.type === "merged") {
			for (const _ of region.mergedLines) sources.push(null);
			return;
		}
		if (isUnresolved(i, regions, takenLines)) {
			seams.push({ region: i, line: sources.length });
		}
		for (const line of pickedConflictLines(region, i, takenLines)) {
			sources.push(line.side);
		}
	});
	return { sources, seams };
}

/**
 * Where each of the text's newline-separated lines starts among the lines a
 * textarea shows, which also breaks a line at a carriage return that no
 * newline follows; one more entry gives the count. Null when every line
 * starts where the text says, which a carriage return closing it leaves true.
 */
export function outputLineStarts(text: string): number[] | null {
	if (!/\r(?!\n|$)/.test(text)) return null;

	const rows = text.split("\n");
	const starts = [0];
	rows.forEach((row, i) => {
		const last = i === rows.length - 1;
		const body = !last && row.endsWith("\r") ? row.slice(0, -1) : row;
		starts.push(starts[i] + body.split("\r").length);
	});
	return starts;
}

/**
 * Takes a line that is not taken, or puts it back when it is, with every line
 * between it and `from` when that is on the same side of the same conflict.
 */
export function toggleLine(
	key: string,
	takenLines: ReadonlySet<string>,
	from = key,
): Set<string> {
	const result = new Set(takenLines);
	const taking = !takenLines.has(key);
	for (const line of keysBetween(from, key)) {
		if (taking) result.add(line);
		else result.delete(line);
	}
	return result;
}

/** The keys of the lines from one to another, in either order, or only the
 *  last when the two are not on one side of one conflict. */
function keysBetween(from: string, to: string): string[] {
	const [side, region, line] = to.split("-");
	const [fromSide, fromRegion, fromLine] = from.split("-");
	if (from === to || side !== fromSide || region !== fromRegion) return [to];

	const first = Math.min(Number(fromLine), Number(line));
	const last = Math.max(Number(fromLine), Number(line));

	return Array.from({ length: last - first + 1 }, (_, i) =>
		pickKey(side, Number(region), first + i),
	);
}

/**
 * Return indices of all conflict regions (for Prev/Next navigation).
 */
export function getConflictIndices(regions: readonly MergeRegion[]): number[] {
	return regions
		.map((r, i) => (r.type === "conflict" ? i : -1))
		.filter((i) => i !== -1);
}
