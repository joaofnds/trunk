import { describe, expect, it } from "vitest";
import { fiftiesPastLimit } from "./long-files.js";

describe(fiftiesPastLimit, () => {
	it.each([
		{ lines: 1, fifties: 0 },
		{ lines: 300, fifties: 0 },
		{ lines: 301, fifties: 1 },
		{ lines: 350, fifties: 1 },
		{ lines: 351, fifties: 2 },
	])("counts $fifties for $lines lines", ({ lines, fifties }) => {
		expect(fiftiesPastLimit("open();\n".repeat(lines))).toBe(fifties);
	});
});
