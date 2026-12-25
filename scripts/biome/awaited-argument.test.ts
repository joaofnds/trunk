import { describe, expect, it } from "vitest";
import { errorsWhere, fixture, lint } from "./plugin-lint.js";

const awaits = (text: string) => text.includes("await ");

describe("awaited-argument.grit", () => {
	it("flags an awaited value that is passed, listed, looped over or written into text", () => {
		const bad = fixture("awaited-argument-bad.ts");

		expect(lint(["awaited-argument"], bad)).toEqual(errorsWhere(bad, awaits));
	});

	it("passes the name of an awaited value", () => {
		expect(
			lint(["awaited-argument"], fixture("awaited-argument-good.ts")),
		).toEqual([]);
	});

	it("flags an awaited value in a component's script and in its markup", () => {
		expect(
			lint(["awaited-argument"], fixture("awaited-argument.svelte.txt")),
		).toEqual([
			{ severity: "error", line: 5 },
			{ severity: "error", line: 10 },
		]);
	});
});
