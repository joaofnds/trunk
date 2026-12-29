import { describe, expect, it } from "vitest";
import { codeFile } from "./code-files.js";
import { unnamedNumbers } from "./unnamed-numbers.js";

describe(unnamedNumbers, () => {
	it.each([
		["one compared with", "if (width < 488) fold();", "488"],
		["one worked with", "const kept = width * 1.5;", "1.5"],
		["one handed over", "oid.slice(0, 7);", "7"],
		["one a variable holds", "let retries = 3;", "3"],
		["one written in another base", "const wide = code > 0x300;", "0x300"],
	])("names %s", (_, source, number) => {
		expect(unnamedNumbers([codeFile("src/tabs.ts", { source })])).toEqual([
			`src/tabs.ts:1: ${number}`,
		]);
	});

	it.each([
		["a constant", "const WAIT = 15 * 60_000;"],
		["a field", "const pill = { fill: 0.14 }; class Strip { #gap = 6; }"],
		["a default", "function indent(depth = 3) {} const { size = 18 } = props;"],
		["a list", "const lanes = [3, 5, 6];"],
		["a type", "let size: 16 | 18;"],
		["a number every reader knows", "scale((2 * done) / 100, 1_000, 0, 1);"],
	])("passes %s", (_, source) => {
		expect(unnamedNumbers([codeFile("src/tabs.ts", { source })])).toEqual([]);
	});

	it.each([
		["a test", "src/tabs.test.ts"],
		["a tool of the repository", "scripts/tabs.ts"],
	])("leaves %s alone", (_, path) => {
		const source = "oid.slice(0, 7);";

		expect(unnamedNumbers([codeFile(path, { source })])).toEqual([]);
	});
});
