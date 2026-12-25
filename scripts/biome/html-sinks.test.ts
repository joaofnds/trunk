import { describe, expect, it } from "vitest";
import { errorsWhere, fixture, lint } from "./plugin-lint.js";

describe("html-sinks.grit", () => {
	it("flags every way its bad fixture writes HTML into the page", () => {
		const bad = fixture("html-sinks-bad.ts");

		expect(lint(["html-sinks"], bad)).toEqual(
			errorsWhere(bad, (text) => text.startsWith("\t")),
		);
	});

	it("passes its good fixture, which reads HTML and writes text", () => {
		expect(lint(["html-sinks"], fixture("html-sinks-good.ts"))).toEqual([]);
	});

	it("flags a sink inside a component's script", () => {
		expect(lint(["html-sinks"], fixture("html-sinks.svelte.txt"))).toEqual([
			{ severity: "error", line: 5 },
		]);
	});
});
