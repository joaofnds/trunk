import { describe, expect, it } from "vitest";
import { commentsIn, lineAt, withoutComments } from "./source-text.js";

describe("commentsIn", () => {
	it.each([
		"<!-- drawn once -->",
		"/* one\n * two */",
		"// to the end of the line",
	])("finds %s", (comment) => {
		expect(commentsIn(`before\n${comment}\nafter`)).toEqual([comment]);
	});

	it.each([
		'const site = "https://example.com";',
		'const relative = "//example.com";',
		"const found = `//div`;",
	])("leaves the slashes that a string holds in %s", (source) => {
		expect(commentsIn(source)).toEqual([]);
	});
});

describe("withoutComments", () => {
	it("keeps every line and column where it was", () => {
		expect(withoutComments("a /* b\nc */ d // e\nf")).toBe(
			"a     \n     d     \nf",
		);
	});
});

describe("lineAt", () => {
	it("counts from one", () => {
		expect(lineAt("a\nb\nc", 2)).toBe(2);
	});
});
