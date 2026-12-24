import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { AUTHOR_COLORS, authorColors } from "./author-colors.js";

/** The names of a team of `count`, none of them alike. */
function team(count: number): string[] {
	return Array.from({ length: count }, (_, index) => `Author ${index}`);
}

describe("AUTHOR_COLORS", () => {
	it("counts the author colors tokens.css declares", () => {
		const tokens = readFileSync(resolve("src/tokens.css"), "utf8");

		const declared = tokens.match(/--author-\d+(?=:)/g) ?? [];

		expect(declared).toEqual(
			Array.from({ length: AUTHOR_COLORS }, (_, color) => `--author-${color}`),
		);
	});
});

describe("authorColors", () => {
	it("gives an author one color in every file no other author of claims it", () => {
		const alone = authorColors(["Ana Lima"]).get("Ana Lima");

		expect(authorColors(["Ana Lima", "Bo Chen"]).get("Ana Lima")).toBe(alone);
	});

	it("gives as many authors as there are colors a color each", () => {
		const names = team(AUTHOR_COLORS);

		const colors = authorColors(names);

		expect(new Set(colors.values()).size).toBe(AUTHOR_COLORS);
	});

	it("gives every author of a larger file a color", () => {
		const names = team(AUTHOR_COLORS * 3);

		const colors = authorColors(names);

		expect(names.filter((name) => colors.get(name) === undefined)).toEqual([]);
	});

	it("spreads the authors of a larger file evenly over the colors", () => {
		const colors = Array.from(authorColors(team(AUTHOR_COLORS * 2)).values());

		const wearers = Map.groupBy(colors, (color) => color);

		expect(Array.from(wearers.values()).map(({ length }) => length)).toEqual(
			Array.from({ length: AUTHOR_COLORS }, () => 2),
		);
	});

	it("gives the same colors whatever order the authors come in", () => {
		const names = team(AUTHOR_COLORS + 3);

		expect(authorColors(names.toReversed())).toEqual(authorColors(names));
	});
});
