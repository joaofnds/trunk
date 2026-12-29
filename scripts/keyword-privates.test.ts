import { describe, expect, it } from "vitest";
import { codeFile } from "./code-files.js";
import { keywordPrivates } from "./keyword-privates.js";

describe(keywordPrivates, () => {
	it.each([
		["a field", "class Tabs { private open = 1; }", "open"],
		["a method", "class Tabs { private async close() {} }", "close"],
		["a getter", "class Tabs { private get first() { return 1; } }", "first"],
	])("names %s", (_, source, name) => {
		expect(keywordPrivates([codeFile("tabs.ts", { source })])).toEqual([
			`tabs.ts:1: ${name}`,
		]);
	});

	it.each([
		["a hash member", "class Tabs { readonly #open = 1; #close() {} }"],
		[
			"a field the constructor is handed",
			"class Tabs { constructor(private readonly clock: Clock) {} }",
		],
		[
			"a constructor no other class may call",
			"class Tabs { private constructor() {} }",
		],
	])("passes %s", (_, source) => {
		expect(keywordPrivates([codeFile("tabs.ts", { source })])).toEqual([]);
	});
});
