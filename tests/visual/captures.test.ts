import { describe, expect, test } from "vitest";
import { capturesAtOnce } from "./captures.js";

describe(capturesAtOnce, () => {
	describe("when no setting names a number", () => {
		test("leaves a core free on a small runner", () => {
			expect(capturesAtOnce(undefined, 3)).toBe(2);
		});

		test("takes five on a machine with more cores than that", () => {
			expect(capturesAtOnce(undefined, 18)).toBe(5);
		});

		test("takes one on a single core", () => {
			expect(capturesAtOnce(undefined, 1)).toBe(1);
		});
	});

	test("takes the number the setting names", () => {
		expect(capturesAtOnce("8", 3)).toBe(8);
	});

	test.for(["0", "2.5", "many"])("rejects a setting of %s", (setting) => {
		expect(() => capturesAtOnce(setting, 3)).toThrow(
			`TRUNK_VISUAL_PAGES must be a whole number of at least 1, not "${setting}"`,
		);
	});
});
