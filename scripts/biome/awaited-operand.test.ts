import { describe, expect, it } from "vitest";
import { errorsWhere, fixture, lint } from "./plugin-lint.js";

/** Each entry of the list the bad fixture returns works on an awaited value, and
 *  an entry is indented twice. */
const listsOperand = (text: string) => /^\t\t\S/.test(text);

describe("awaited-operand.grit", () => {
	it("flags an awaited value that is read, called, negated or combined where it is awaited", () => {
		const bad = fixture("awaited-operand-bad.ts");

		expect(lint(["awaited-operand"], bad)).toEqual(
			errorsWhere(bad, listsOperand),
		);
	});

	it("passes an awaited value that is named, or that is the whole condition or branch", () => {
		expect(
			lint(["awaited-operand"], fixture("awaited-operand-good.ts")),
		).toEqual([]);
	});

	it("flags an awaited value in a component's script and in its markup", () => {
		expect(
			lint(["awaited-operand"], fixture("awaited-operand.svelte.txt")),
		).toEqual([
			{ severity: "error", line: 7 },
			{ severity: "error", line: 12 },
		]);
	});
});
