import type { SourceLine } from "../../../lib/merge/taken-lines.js";

export function oursLine(region: number, index: number): SourceLine {
	return { side: "ours", region, index };
}

export function theirsLine(region: number, index: number): SourceLine {
	return { side: "theirs", region, index };
}
