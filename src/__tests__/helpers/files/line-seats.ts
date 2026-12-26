import type { DiffLine } from "../../../lib/command-replies.js";
import { pairLines } from "../../../lib/files/line-pairs.js";

export function seats(
	lines: readonly DiffLine[],
): [string | null, string | null][] {
	return pairLines(lines).map(({ left, right }) => [
		left?.line.content ?? null,
		right?.line.content ?? null,
	]);
}
