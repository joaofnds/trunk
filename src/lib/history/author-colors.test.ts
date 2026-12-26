import { describe, expect, it } from "vitest";
import { DeclaredTokens } from "../../__tests__/helpers/declared-tokens.js";
import { AUTHOR_COLORS, authorColors } from "./author-colors.js";

function team(count: number): string[] {
	return Array.from({ length: count }, (_, index) => `Author ${index}`);
}

describe("the author colors", () => {
	it("counts the author colors tokens.css declares", () => {
		const declared = new DeclaredTokens("tokens.css").names("--author-");

		expect(declared).toEqual(
			Array.from({ length: AUTHOR_COLORS }, (_, color) => `--author-${color}`),
		);
	});
});

describe(authorColors, () => {
	it("gives an author the same color in every file where nobody else takes it", () => {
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
