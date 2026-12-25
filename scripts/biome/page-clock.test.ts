import { describe, expect, it } from "vitest";
import { errorsWhere, fixture, lint } from "./plugin-lint.js";

/** Each entry of the list the bad fixture returns reads the clock, and an entry
 *  is indented twice. */
const listsRead = (text: string) => /^\t\t\S/.test(text);

describe("page-clock.grit", () => {
	it("flags every way its bad fixture reads the page's clock", () => {
		const bad = fixture("page-clock-bad.ts");

		expect(lint(["page-clock"], bad)).toEqual(errorsWhere(bad, listsRead));
	});

	it("passes its good fixture, which counts on a clock it is handed", () => {
		expect(lint(["page-clock"], fixture("page-clock-good.ts"))).toEqual([]);
	});

	it("flags a timer in a component's script and in its markup", () => {
		expect(lint(["page-clock"], fixture("page-clock.svelte.txt"))).toEqual([
			{ severity: "error", line: 4 },
			{ severity: "error", line: 8 },
		]);
	});
});
