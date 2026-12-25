import { describe, expect, it } from "vitest";
import { errorsWhere, fixture, lint } from "./plugin-lint.js";

/** Each entry of the list the bad fixture returns is drawn at random, and an
 *  entry is indented twice. */
const listsDraw = (text: string) => /^\t\t\S/.test(text);

describe("page-random.grit", () => {
	it("flags every way its bad fixture draws at random", () => {
		const bad = fixture("page-random-bad.ts");

		expect(lint(["page-random"], bad)).toEqual(errorsWhere(bad, listsDraw));
	});

	it("passes its good fixture, which is handed what it draws from", () => {
		expect(lint(["page-random"], fixture("page-random-good.ts"))).toEqual([]);
	});

	it("flags an id a component makes up", () => {
		expect(lint(["page-random"], fixture("page-random.svelte.txt"))).toEqual([
			{ severity: "error", line: 2 },
		]);
	});
});
