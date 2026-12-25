import { describe, expect, it } from "vitest";
import { errorsWhere, fixture, lint } from "./plugin-lint.js";

/** The bad fixture opens a parameter list on each of these lines. */
const takesTexts = (text: string) =>
	/^\s*(?:export|constructor|readonly).*\(/.test(text);

describe("swappable-strings.grit", () => {
	it("flags every way its bad fixture takes two texts side by side", () => {
		const bad = fixture("swappable-strings-bad.ts");

		expect(lint(["swappable-strings"], bad)).toEqual(
			errorsWhere(bad, takesTexts),
		);
	});

	it("passes its good fixture, where a call names the texts or their order is a convention", () => {
		expect(
			lint(["swappable-strings"], fixture("swappable-strings-good.ts")),
		).toEqual([]);
	});

	it("flags a component's functions and snippets", () => {
		expect(
			lint(["swappable-strings"], fixture("swappable-strings.svelte.txt")),
		).toEqual([
			{ severity: "error", line: 2 },
			{ severity: "error", line: 7 },
		]);
	});
});
