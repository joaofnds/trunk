import { describe, expect, it } from "vitest";
import { fixture, lint } from "./plugin-lint.js";

describe("scoped-focus.grit", () => {
	it("flags a rule that looks for focus only among the component's own elements", () => {
		expect(lint(["scoped-focus"], fixture("scoped-focus.svelte.txt"))).toEqual([
			{ severity: "error", line: 8 },
			{ severity: "error", line: 9 },
			{ severity: "error", line: 10 },
		]);
	});
});
