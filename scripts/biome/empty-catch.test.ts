import { describe, expect, it } from "vitest";
import { errorsWhere, fixture, lint } from "./plugin-lint.js";

/** Each statement of the bad fixture swallows a failure, and a statement opens
 *  on a line indented once. */
const opensStatement = (text: string) => /^\t(?:work|try)/.test(text);

describe("empty-catch.grit", () => {
	it("flags every way its bad fixture drops a failure", () => {
		const bad = fixture("empty-catch-bad.ts");

		expect(lint(["empty-catch"], bad)).toEqual(
			errorsWhere(bad, opensStatement),
		);
	});

	it("passes its good fixture, which reports a failure, answers it, or says why it can be left", () => {
		expect(lint(["empty-catch"], fixture("empty-catch-good.ts"))).toEqual([]);
	});

	it("flags a dropped failure inside a component's script", () => {
		expect(lint(["empty-catch"], fixture("empty-catch.svelte.txt"))).toEqual([
			{ severity: "error", line: 3 },
		]);
	});
});
