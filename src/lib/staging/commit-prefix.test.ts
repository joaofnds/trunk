import { describe, expect, it } from "vitest";
import { parseSummary, prefixToneVar } from "./commit-prefix.js";
import CASES from "./commit-prefix-cases.json";

describe("parseSummary", () => {
	it.each(CASES.summaries)("reads $summary", ({ summary, parsed }) => {
		expect(parseSummary(summary)).toEqual(
			parsed ?? { prefix: null, scope: null, bang: null, rest: summary },
		);
	});
});

describe("prefixToneVar", () => {
	it.each(CASES.tones)("paints $prefix in $tone", ({ prefix, tone }) => {
		expect(prefixToneVar(prefix)).toBe(tone);
	});
});
