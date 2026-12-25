import { describe, expect, it } from "vitest";
import { errorsWhere, fixture, lint } from "./plugin-lint.js";

const RULE = ["readonly-members"];
const isMutable = (text: string) => text.endsWith("// mutable");

describe("readonly-members.grit", () => {
	it("flags every mutable member and collection of a named record", () => {
		const bad = fixture("readonly-members-bad.ts");

		expect(lint(RULE, bad)).toEqual(errorsWhere(bad, isMutable));
	});

	it("passes readonly members and collections, methods and types written in place", () => {
		expect(lint(RULE, fixture("readonly-members-good.ts"))).toEqual([]);
	});

	it("flags the collections of a component's props, but not the props", () => {
		const component = fixture("readonly-members.svelte.txt");

		expect(lint(RULE, component)).toEqual(errorsWhere(component, isMutable));
	});
});
