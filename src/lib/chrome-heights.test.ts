import { describe, expect, it } from "vitest";
import { treeIndent, UNIT } from "./chrome-heights.js";

describe(treeIndent, () => {
	it("insets a tree row one gutter step, plus four units per level of nesting", () => {
		expect(treeIndent(0)).toBe(`${2 * UNIT}px`);
		expect(treeIndent(1)).toBe(`${6 * UNIT}px`);
		expect(treeIndent(3)).toBe(`${14 * UNIT}px`);
	});
});
