import { describe, expect, it } from "vitest";
import { errorsWhere, fixture, lint } from "./plugin-lint.js";

describe("lowercase-handlers.grit", () => {
	it("flags a handler prop in camel case, and no other name", () => {
		const component = fixture("lowercase-handlers.svelte.txt");

		expect(lint(["lowercase-handlers"], component)).toEqual(
			errorsWhere(component, /\/\/ camel case$/),
		);
	});
});
