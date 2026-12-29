import { describe, expect, it } from "vitest";
import { codeFile } from "./code-files.js";
import { misusedSteps } from "./misused-steps.js";

describe(misusedSteps, () => {
	it.each([
		["a value outside", "pages.map((page) => { last = page; });", "last"],
		["a count outside", "pages.map((page) => { seen += 1; });", "seen"],
		["a counter outside", "pages.map(() => seen++);", "seen"],
		["a list outside", "pages.map((page) => kept.push(page));", "kept"],
		[
			"a field of its owner",
			"pages.map((page) => { this.a = page; });",
			"this",
		],
		["an entry outside", "pages.map((page) => { kept[0] = page; });", "kept"],
	])("names a step that changes %s", (_, source, changed) => {
		expect(misusedSteps([codeFile("page.ts", { source })])).toEqual([
			`page.ts:1: map changes ${changed}`,
		]);
	});

	it("names a step that is a loop", () => {
		const source = "pages.forEach((page, at) => show(page, at));";

		expect(misusedSteps([codeFile("page.ts", { source })])).toEqual([
			"page.ts:1: forEach is a loop",
		]);
	});

	it("names an error thrown to its own catch", () => {
		const source =
			"try {\nif (gone) throw new Error();\n} catch (error) {\nshow(error);\n}";

		expect(misusedSteps([codeFile("page.ts", { source })])).toEqual([
			"page.ts:1: throws to its own catch",
		]);
	});

	it("names one in a component", () => {
		const source =
			'<p>a</p>\n<script lang="ts">\npages.map(() => seen++);\n</script>';

		expect(misusedSteps([codeFile("Page.svelte", { source })])).toEqual([
			"Page.svelte:3: map changes seen",
		]);
	});

	it.each([
		["a plain transformation", "pages.map((page) => page.name);"],
		[
			"a change of the step's own value",
			"pages.map((page) => { const kept = []; kept.push(page); return kept; });",
		],
		[
			"a change of its own part of an item",
			"pages.map(({ kept }) => kept.push(1));",
		],
		["a handler", "button.on(() => { seen += 1; });"],
		["an error for a caller", "try { read(); } finally { throw new Error(); }"],
		[
			"an error thrown again by the catch",
			"try { read(); } catch (error) { throw error; }",
		],
		[
			"an error thrown by a function the block declares",
			"try { read(() => { throw new Error(); }); } catch { show(); }",
		],
	])("passes %s", (_, source) => {
		expect(misusedSteps([codeFile("page.ts", { source })])).toEqual([]);
	});
});
