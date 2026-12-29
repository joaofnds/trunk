import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { bareFlags } from "./bare-flags.js";
import { repositoryFiles } from "./repository-files.js";

describe(bareFlags, () => {
	it.each([
		[
			"a function",
			"function show(open: boolean) {}\nshow(true);",
			"show(true)",
		],
		[
			"a function held by a constant",
			"const show = (open: boolean) => {};\nshow(true);",
			"show(true)",
		],
		[
			"a function whose flag has a value of its own",
			"function show(open = false) {}\nshow(true);",
			"show(true)",
		],
		[
			"a method",
			"class Page { show(open: boolean) {} }\nnew Page().show(true);",
			"new Page().show(true)",
		],
		[
			"a private method",
			"class Page { #show(open: boolean) {}\nopen() { this.#show(true); } }",
			"this.#show(true)",
		],
		[
			"a method of an interface",
			"interface Page { show(open: boolean): void; }\npage.show(true);",
			"page.show(true)",
		],
		[
			"a function a field holds",
			"interface Page { show: (open: boolean) => void; }\npage.show(true);",
			"page.show(true)",
		],
	])("names a call of %s", (_, source, call) => {
		const found = bareFlags(new Map([["page.ts", source]]));

		expect(found).toEqual([`page.ts:2: ${call}`]);
	});

	it("names a call beside other values", () => {
		const sources = new Map([
			["page.ts", "function show(page: Page, open: boolean) {}"],
			["window.ts", "show(page, false);"],
		]);

		expect(bareFlags(sources)).toEqual(["window.ts:1: show(page, false)"]);
	});

	it("names a call of a constructor", () => {
		const source =
			"class Page { constructor(open: boolean) {} }\nnew Page(true);";

		expect(bareFlags(new Map([["page.ts", source]]))).toEqual([
			"page.ts:2: new Page(true)",
		]);
	});

	it.each([
		["the script", '<script lang="ts">\npage.show(true);\n</script>', 2],
		[
			"a handler",
			"<p>a</p>\n<button onclick={() => page.show(true)}>b</button>",
			2,
		],
	])("names one in %s of a component", (_, source, line) => {
		const sources = new Map([
			["page.ts", "class Page { show(open: boolean) {} }"],
			["Page.svelte", source],
		]);

		expect(bareFlags(sources)).toEqual([
			`Page.svelte:${line}: page.show(true)`,
		]);
	});

	it.each([
		["a flag that a name explains", "show(open);"],
		["a flag that a field explains", "show({ open: true });"],
		["a value the function takes as anything", "save(true);"],
		["a function of another library", "state(true);"],
	])("passes %s", (_, call) => {
		const source = `function show(open: boolean) {}\nfunction save(value: unknown) {}\n${call}`;

		expect(bareFlags(new Map([["page.ts", source]]))).toEqual([]);
	});

	it("passes the only value of a function that sets it", () => {
		const source = "function setOpen(open: boolean) {}\nsetOpen(true);";

		expect(bareFlags(new Map([["page.ts", source]]))).toEqual([]);
	});

	it("names a flag beside the value that a function sets", () => {
		const source =
			"function setOpen(page: Page, open: boolean) {}\nsetOpen(page, true);";

		expect(bareFlags(new Map([["page.ts", source]]))).toEqual([
			"page.ts:2: setOpen(page, true)",
		]);
	});
});

describe("the TypeScript code", () => {
	it("hands no function of its own a bare true or false", () => {
		const sources = new Map(
			repositoryFiles()
				.filter((path) => /^[^/]*\.ts$|^(src|scripts|tests)\//.test(path))
				.filter((path) => /\.(ts|svelte)$/.test(path))
				.map((path) => [path, readFileSync(path, "utf8")]),
		);

		expect(bareFlags(sources)).toEqual([]);
	});
});
