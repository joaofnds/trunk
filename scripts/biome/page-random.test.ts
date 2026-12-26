import { describe, expect, it } from "vitest";
import { errorsWhere, fixture, lint } from "./plugin-lint.js";

const DRAW = /^\t\t\S/;

describe("page-random.grit", () => {
	it("flags every way its bad fixture draws at random", () => {
		const bad = fixture("page-random-bad.ts");

		expect(lint(["page-random"], bad)).toEqual(errorsWhere(bad, DRAW));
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
