import { describe, expect, it } from "vitest";
import { errorsWhere, fixture, lint } from "./plugin-lint.js";

describe("lib-imports.grit", () => {
	it("flags every way its bad fixture imports a component", () => {
		const bad = fixture("lib-imports-bad.ts");

		expect(lint(["lib-imports"], bad)).toEqual(
			errorsWhere(bad, (text) => text.includes("/components/")),
		);
	});

	it("passes its good fixture, which imports from the library alone", () => {
		expect(lint(["lib-imports"], fixture("lib-imports-good.ts"))).toEqual([]);
	});
});
