import { describe, expect, it } from "vitest";
import { errorsWhere, fixture, lint } from "./plugin-lint.js";

/** Each entry of the list the bad fixture returns is a claim, and an entry is
 *  indented twice. */
const listsClaim = (text: string) => /^\t\t\S/.test(text);

describe("type-assertions.grit", () => {
	it("flags every claim its bad fixture makes about a type", () => {
		const bad = fixture("type-assertions-bad.ts");

		expect(lint(["type-assertions"], bad)).toEqual(
			errorsWhere(bad, listsClaim),
		);
	});

	it("passes a const, a branded type and a value that is tested", () => {
		expect(
			lint(["type-assertions"], fixture("type-assertions-good.ts")),
		).toEqual([]);
	});

	it("flags a claim in a component's script and in its markup", () => {
		expect(
			lint(["type-assertions"], fixture("type-assertions.svelte.txt")),
		).toEqual([
			{ severity: "error", line: 4 },
			{ severity: "error", line: 8 },
		]);
	});
});
