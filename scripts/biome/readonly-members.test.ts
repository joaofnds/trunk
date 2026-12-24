import { describe, expect, it } from "vitest";
import { errorsWhere, fixture, lint } from "./plugin-lint";

const RULE = ["readonly-members"];
const isMutable = (text: string) => text.endsWith("// mutable");

describe("readonly-members.grit", () => {
	it("flags every mutable member of a named record", () => {
		const bad = fixture("readonly-members-bad.ts");

		expect(lint(RULE, bad)).toEqual(errorsWhere(bad, isMutable));
	});

	it("passes readonly members, methods and types written in place", () => {
		expect(lint(RULE, fixture("readonly-members-good.ts"))).toEqual([]);
	});

	it("passes a component's props, and flags its other records", () => {
		const component = fixture("readonly-members.svelte.txt");

		expect(lint(RULE, component)).toEqual(errorsWhere(component, isMutable));
	});
});
