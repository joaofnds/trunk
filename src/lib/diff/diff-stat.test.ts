import { describe, expect, it } from "vitest";
import { diffBarShare } from "./diff-stat.js";

describe(diffBarShare, () => {
	it("is nothing for a change with no lines", () => {
		expect(diffBarShare(0)).toBe(0);
	});

	it("is a tenth of the column for one line, enough to see", () => {
		expect(diffBarShare(1)).toBeCloseTo(0.1, 2);
	});

	it("is longer for a bigger change", () => {
		expect(diffBarShare(100)).toBeGreaterThan(diffBarShare(10));
	});

	it("is the whole column from a thousand lines on", () => {
		expect(diffBarShare(1000)).toBe(1);
		expect(diffBarShare(40000)).toBe(1);
	});
});
