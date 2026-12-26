import { describe, expect, it } from "vitest";
import { errorsWhere, fixture, lint } from "./plugin-lint.js";

const STATEMENT = /^\t(?:if|for|while) /;

describe("unbraced-body.grit", () => {
	it("flags a body on another line and a chain braced in part", () => {
		const bad = fixture("unbraced-body-bad.ts");

		expect(lint(["unbraced-body"], bad)).toEqual(errorsWhere(bad, STATEMENT));
	});

	it("passes braces and a body on its statement's own line", () => {
		expect(lint(["unbraced-body"], fixture("unbraced-body-good.ts"))).toEqual(
			[],
		);
	});

	it("flags an else in a component's script and a loop in its markup", () => {
		expect(
			lint(["unbraced-body"], fixture("unbraced-body.svelte.txt")),
		).toEqual([
			{ severity: "error", line: 7 },
			{ severity: "error", line: 14 },
		]);
	});
});
