import type { MergeRegion } from "../command-replies.js";
import {
	linesOf,
	type MergeSide,
	type SourceLine,
	type TakenLines,
} from "./taken-lines.js";

export type ConflictRegion = Extract<
	MergeRegion,
	{ readonly type: "conflict" }
>;

/** The lines a conflict gives the output, every current one before the
 *  incoming ones. */
export function* takenFrom(
	conflict: ConflictRegion,
	region: number,
	taken: TakenLines,
): Generator<SourceLine & { readonly text: string }> {
	for (const side of ["ours", "theirs"] as const) {
		for (const [index, text] of linesOf(conflict, side).entries()) {
			const line = { side, region, index, text };
			if (taken.has(line)) yield line;
		}
	}
}

export function mergedOutput(
	regions: readonly MergeRegion[],
	taken: TakenLines,
): string {
	return regions
		.flatMap((region, i) =>
			region.type === "merged"
				? region.mergedLines
				: Array.from(takenFrom(region, i, taken), (line) => line.text),
		)
		.join("\n");
}

/** Typed output is saved with this, because a textarea hands back every line
 *  ending as a bare newline. */
export type LineEnding = "\r\n" | "\n";

export function lineEndingOf(regions: readonly MergeRegion[]): LineEnding {
	const broken = (["ours", "theirs"] as const).flatMap((side) =>
		brokenLines(regions, side),
	);
	const crlf = broken.filter((line) => line.endsWith("\r")).length;

	return crlf * 2 > broken.length ? "\r\n" : "\n";
}

function brokenLines(
	regions: readonly MergeRegion[],
	side: MergeSide,
): string[] {
	return regions
		.flatMap((region) =>
			region.type === "merged" ? region.mergedLines : linesOf(region, side),
		)
		.slice(0, -1);
}

export type OutputSource = MergeSide | null;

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
	taken: TakenLines,
): OutputLayout {
	const sources: OutputSource[] = [];
	const seams: OutputSeam[] = [];
	regions.forEach((region, i) => {
		if (region.type === "merged") {
			for (const _ of region.mergedLines) sources.push(null);
			return;
		}

		if (!taken.resolves(i, regions)) {
			seams.push({ region: i, line: sources.length });
		}
		for (const line of takenFrom(region, i, taken)) sources.push(line.side);
	});
	return { sources, seams };
}

/** A textarea also breaks a line at a carriage return that no newline
 *  follows. One more entry gives the count. Null when every line starts
 *  where the text says. */
export function outputLineStarts(text: string): number[] | null {
	if (!/\r(?!\n|$)/.test(text)) return null;

	const rows = text.split("\n");
	let next = 0;
	const starts = [next];
	rows.forEach((row, i) => {
		const last = i === rows.length - 1;
		const body = !last && row.endsWith("\r") ? row.slice(0, -1) : row;
		next += body.split("\r").length;
		starts.push(next);
	});
	return starts;
}
