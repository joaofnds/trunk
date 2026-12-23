import { describe, expect, it } from "vitest";
import { MERGE_LINE_HEIGHT, mergeLineHeight } from "./merge-line-height.js";

describe(mergeLineHeight, () => {
	it.each([
		[`${"a".repeat(34)}\t${"a".repeat(34)}`, 35, 3],
		[`${"a".repeat(30)}漢${"b".repeat(30)}`, 31, 3],
		["\t".repeat(5), 5, 5],
	] as const)(
		"moves a character across a soft break when it cannot fit (%s at %i columns)",
		(line, width, rows) => {
			expect(mergeLineHeight(line, width)).toBe(rows * MERGE_LINE_HEIGHT);
		},
	);
});
