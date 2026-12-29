import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { repositoryFiles } from "./repository-files.js";
import { unclearNames } from "./unclear-names.js";

describe(unclearNames, () => {
	describe("abbreviations", () => {
		it.each([
			["a variable", "const ctx = open();"],
			["a parameter", "function save(ctx: Page) {}"],
			["a parameter of a callback", "save((ctx) => ctx.close());"],
			["a parameter of a type", "type Save = (ctx: Page) => void;"],
			["a part taken from an object", "const { page: ctx } = window;"],
			["a function", "function ctx() {}"],
			["a property", "class Page { ctx = 1; }"],
			["a method", "class Page { ctx() {} }"],
			["a getter", "class Page { get ctx() { return 1; } }"],
			["a field of an interface", "interface Page { ctx: string; }"],
		])("names %s", (_, source) => {
			expect(unclearNames(new Map([["page.ts", source]]))).toEqual([
				"page.ts: ctx, write context for ctx",
			]);
		});

		it.each([
			["in the middle of a name", "const pageCtxId = 1;", "pageCtxId"],
			["at the start of a name", "const ctxId = 1;", "ctxId"],
			["in a constant", "const PAGE_CTX = 1;", "PAGE_CTX"],
		])("names one %s", (_, source, name) => {
			expect(unclearNames(new Map([["page.ts", source]]))).toEqual([
				`page.ts: ${name}, write context for ctx`,
			]);
		});

		it.each([
			["a whole word that starts with one", "const element = 1;"],
			["a name another library chose", "open({ ctx: 1 });"],
			["a use of one", "page.ctx.close();"],
			["text", 'const page = "ctx";'],
		])("passes %s", (_, source) => {
			expect(unclearNames(new Map([["page.ts", source]]))).toEqual([]);
		});
	});

	describe("one-letter names", () => {
		it.each([
			["a variable", "function save() {\nconst p = 1;\nopen(p);\nclose(p);\n}"],
			["a parameter", "function save(p: Page) {\nopen(p);\nclose(p);\n}"],
			["a parameter of a callback", "save((p) => {\nopen(p);\nclose(p);\n});"],
			[
				"the variable of a loop",
				"for (const p of a) {\nopen(p);\nclose(p);\n}",
			],
			["a field of an interface", "interface Page { p: string; }"],
		])("names %s that lives longer than three lines", (_, source) => {
			expect(unclearNames(new Map([["page.ts", source]]))).toEqual([
				"page.ts: p, lives longer than 3 lines",
			]);
		});

		it.each([
			["one that lives three lines", "for (const p of a) {\nopen(p);\n}"],
			["the places of a point", "interface Point { x: number; y: number; }"],
			["a value nothing reads", "save((_) => {\nopen();\nclose();\n});"],
		])("passes %s", (_, source) => {
			expect(unclearNames(new Map([["page.ts", source]]))).toEqual([]);
		});
	});

	describe("caught errors", () => {
		it("names one with another name", () => {
			const source = "try {\nopen();\n} catch (refusal) {\nsay(refusal);\n}";

			expect(unclearNames(new Map([["page.ts", source]]))).toEqual([
				"page.ts: refusal, call what is caught error",
			]);
		});

		it.each(["error", "_error"])("passes one called %s", (name) => {
			const source = `try {\nopen();\n} catch (${name}) {\nclose();\n}`;

			expect(unclearNames(new Map([["page.ts", source]]))).toEqual([]);
		});
	});

	describe("components", () => {
		it.each([
			["the script", '<script lang="ts">\nconst ctx = 1;\n</script>'],
			["an item of a list", "{#each pages as ctx}<p>a</p>{/each}"],
			["the index of a list", "{#each pages as page, ctx}<p>a</p>{/each}"],
			["a part of an item", "{#each pages as { ctx }}<p>a</p>{/each}"],
			["a parameter of a snippet", "{#snippet row(ctx)}<p>a</p>{/snippet}"],
			["a handler", "<button onclick={(ctx) => ctx.close()}>a</button>"],
			["a constant", "{#if a}{@const ctx = 1}<p>a</p>{/if}"],
		])("names one in %s", (_, source) => {
			expect(unclearNames(new Map([["Page.svelte", source]]))).toEqual([
				"Page.svelte: ctx, write context for ctx",
			]);
		});

		it("names a one-letter item of a long list", () => {
			const source = "{#each pages as p}\n<p>\n{p}\n</p>\n{/each}";

			expect(unclearNames(new Map([["Page.svelte", source]]))).toEqual([
				"Page.svelte: p, lives longer than 3 lines",
			]);
		});

		it("passes a one-letter item of a short list", () => {
			const source = "{#each pages as p}\n<p>{p}</p>\n{/each}";

			expect(unclearNames(new Map([["Page.svelte", source]]))).toEqual([]);
		});
	});
});

describe("the TypeScript code", () => {
	it("declares no unclear name", () => {
		const sources = new Map(
			repositoryFiles()
				.filter((path) => /^[^/]*\.ts$|^(src|scripts|tests)\//.test(path))
				.filter((path) => /\.(ts|svelte)$/.test(path))
				.map((path) => [path, readFileSync(path, "utf8")]),
		);

		expect(unclearNames(sources)).toEqual([]);
	});
});
