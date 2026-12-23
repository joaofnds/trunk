import { describe, expect, it } from "vitest";
import { DEFAULT_WIDTHS } from "./column-widths.js";
import { sanitizeLegacyColumnWidths } from "./stored-column-widths.js";

describe("sanitizeLegacyColumnWidths", () => {
	it("keeps a width the user could have set", () => {
		const widths = sanitizeLegacyColumnWidths({
			...DEFAULT_WIDTHS,
			author: 180,
		});

		expect(widths.author).toBe(180);
	});

	it("fills a key the stored layout never had", () => {
		const stored = { ref: 150 };

		expect(sanitizeLegacyColumnWidths(stored).sha).toBe(DEFAULT_WIDTHS.sha);
	});

	describe("when the stored value is not a usable width", () => {
		const unusable = [
			["null", null],
			["a string", "120"],
			["NaN", Number.NaN],
			["infinity", Number.POSITIVE_INFINITY],
			["negative", -40],
			["zero", 0],
			["an object", {}],
		] as const;

		it.each(unusable)("falls back to the default for %s", (_name, value) => {
			const stored = { author: value };

			expect(sanitizeLegacyColumnWidths(stored).author).toBe(
				DEFAULT_WIDTHS.author,
			);
		});
	});

	it("keeps a width however wide the user left it", () => {
		const stored = { graph: 900 };

		expect(sanitizeLegacyColumnWidths(stored).graph).toBe(900);
	});

	describe("when there is no stored layout at all", () => {
		it("returns the defaults", () => {
			expect(sanitizeLegacyColumnWidths(undefined)).toEqual(DEFAULT_WIDTHS);
		});
	});
});
