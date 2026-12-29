import { describe, expect, it } from "vitest";
import { errorsWhere, fixture, lint } from "./plugin-lint.js";

const STATEMENT = /^\t(?:work\(|try)/;

describe("unexplained-failure.grit", () => {
	it("flags every message in its bad fixture that leaves the reason out", () => {
		const bad = fixture("unexplained-failure-bad.ts");

		expect(lint(["unexplained-failure"], bad)).toEqual(
			errorsWhere(bad, STATEMENT),
		);
	});

	it("passes its good fixture, which gives the reason or reports nothing", () => {
		expect(
			lint(["unexplained-failure"], fixture("unexplained-failure-good.ts")),
		).toEqual([]);
	});

	it("flags an unexplained failure inside a component's script", () => {
		expect(
			lint(["unexplained-failure"], fixture("unexplained-failure.svelte.txt")),
		).toEqual([{ severity: "error", line: 3 }]);
	});
});
