import { describe, expect, it } from "vitest";
import { columnsUpTo, displayColumns } from "./display-columns.js";

const TABS = { tabSize: 4, invisibles: false };

describe("displayColumns", () => {
	it.each([
		["\t", 4],
		["abcde\t", 8],
	])(
		"advances %j to the next tab stop, reaching column %i",
		(text, columns) => {
			expect(displayColumns(text, TABS)).toBe(columns);
		},
	);

	it("counts a tab as one cell when invisibles are shown", () => {
		expect(displayColumns("\t", { ...TABS, invisibles: true })).toBe(1);
	});

	it("counts an East Asian wide character as two columns", () => {
		expect(displayColumns("漢字", TABS)).toBe(4);
	});

	it("counts a combining mark as no columns of its own", () => {
		expect(displayColumns("e\u0301", TABS)).toBe(1);
	});

	it("counts an astral character once rather than per UTF-16 unit", () => {
		expect(displayColumns("\u{1D400}", TABS)).toBe(1);
	});
});

describe("columnsUpTo", () => {
	it("fits the whole string when the limit is its own column count", () => {
		const text = "\tconst x = 1;";

		const units = columnsUpTo(text, {
			limit: displayColumns(text, TABS),
			tabSize: 4,
			invisibles: false,
		});

		expect(units).toBe(text.length);
	});

	it("stops before the character that would overflow the limit", () => {
		expect(
			columnsUpTo("abcdef", { limit: 4, tabSize: 4, invisibles: false }),
		).toBe(4);
	});

	it("keeps an astral character whole rather than splitting its surrogates", () => {
		expect(
			columnsUpTo("a\u{1D400}", { limit: 1, tabSize: 4, invisibles: false }),
		).toBe(1);
	});

	it("counts a wide character only when both its columns fit", () => {
		expect(
			columnsUpTo("a漢", { limit: 2, tabSize: 4, invisibles: false }),
		).toBe(1);
	});
});
