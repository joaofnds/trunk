import { describe, expect, it } from "vitest";
import { errorsWhere, fixture, lint } from "./plugin-lint.js";

/** Each entry of the list the bad fixture returns is a copy, and an entry is
 *  indented twice. */
const listsCopy = (text: string) => /^\t\t\[/.test(text);

describe("lone-spread.grit", () => {
	it("flags every array that holds one spread and nothing else", () => {
		const bad = fixture("lone-spread-bad.ts");

		expect(lint(["lone-spread"], bad)).toEqual(errorsWhere(bad, listsCopy));
	});

	it("passes a spread beside another value, in a call or in an object", () => {
		expect(lint(["lone-spread"], fixture("lone-spread-good.ts"))).toEqual([]);
	});

	it("flags a copy in a component's script and in its markup", () => {
		expect(lint(["lone-spread"], fixture("lone-spread.svelte.txt"))).toEqual([
			{ severity: "error", line: 4 },
			{ severity: "error", line: 8 },
		]);
	});
});
