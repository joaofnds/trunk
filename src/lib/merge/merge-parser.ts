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

/** Typed output is saved with this, because a textarea hands back every line
 *  ending as a bare newline. */
export type LineEnding = "\r\n" | "\n";

export function lineEndingOf(regions: readonly MergeRegion[]): LineEnding {
	const broken = (["oursLines", "theirsLines"] as const).flatMap((side) =>
		brokenLines(regions, side),
	);
	const crlf = broken.filter((line) => line.endsWith("\r")).length;

	return crlf * 2 > broken.length ? "\r\n" : "\n";
}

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

export function computeOutput(
	regions: readonly MergeRegion[],
	takenLines: ReadonlySet<string>,
): string {
	return outputRegions(regions, takenLines).flat().join("\n");
}

/** A side that deleted the lines has a single key, so taking the deletion is
 *  a choice the selection records. */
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

export function takeAll(
	side: "ours" | "theirs",
	regions: readonly MergeRegion[],
): Set<string> {
	return new Set(
		getConflictIndices(regions).flatMap((i) => sideKeys(side, i, regions)),
	);
}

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
		for (const k of keys) {
			result.delete(k);
		}
	} else {
		for (const k of keys) {
			result.add(k);
		}
	}

	return result;
}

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

export interface OutputSeam {
	readonly region: number;
	readonly line: number;
}

export interface OutputLayout {
	readonly sources: readonly OutputSource[] | null;
	readonly seams: readonly OutputSeam[];
}

export function outputLayout(
	regions: readonly MergeRegion[],
	takenLines: ReadonlySet<string>,
): OutputLayout {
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

/** A textarea also breaks a line at a carriage return that no newline
 *  follows. One more entry gives the count. Null when every line starts
 *  where the text says. */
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

export function toggleLine(
	key: string,
	takenLines: ReadonlySet<string>,
	from: string,
): Set<string> {
	const result = new Set(takenLines);
	const taking = !takenLines.has(key);
	for (const line of keysBetween({ from, to: key })) {
		if (taking) result.add(line);
		else result.delete(line);
	}
	return result;
}

function keysBetween({
	from,
	to,
}: {
	readonly from: string;
	readonly to: string;
}): string[] {
	const [side, region, line] = to.split("-");
	const [fromSide, fromRegion, fromLine] = from.split("-");
	if (from === to || side !== fromSide || region !== fromRegion) return [to];

	const first = Math.min(Number(fromLine), Number(line));
	const last = Math.max(Number(fromLine), Number(line));

	return Array.from({ length: last - first + 1 }, (_, i) =>
		pickKey(side, Number(region), first + i),
	);
}

export function getConflictIndices(regions: readonly MergeRegion[]): number[] {
	return regions
		.map((r, i) => (r.type === "conflict" ? i : -1))
		.filter((i) => i !== -1);
}
