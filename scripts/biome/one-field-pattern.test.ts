import { describe, expect, it } from "vitest";
import { errorsWhere, fixture, lint } from "./plugin-lint.js";

const declares = (text: string) => text.startsWith("\tconst ");

describe("one-field-pattern.grit", () => {
	it("flags a pattern that takes one field or one entry", () => {
		const bad = fixture("one-field-pattern-bad.ts");

		expect(lint(["one-field-pattern"], bad)).toEqual(
			errorsWhere(bad, declares),
		);
	});

	it("passes a pattern that takes several, the rest, a parameter or a loop's entry", () => {
		expect(
			lint(["one-field-pattern"], fixture("one-field-pattern-good.ts")),
		).toEqual([]);
	});

	it("flags a pattern in a component's script and markup, and passes its props", () => {
		expect(
			lint(["one-field-pattern"], fixture("one-field-pattern.svelte.txt")),
		).toEqual([
			{ severity: "error", line: 4 },
			{ severity: "error", line: 9 },
		]);
	});
});
