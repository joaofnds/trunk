import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { crowdedEarlyReturns } from "./early-returns.js";
import { repositoryFiles } from "./repository-files.js";

describe("crowdedEarlyReturns", () => {
	it.each([
		["a return", "if (!open) return;\nwrite();", "if (!open) return;"],
		["a throw", "if (!open) throw gone;\nwrite();", "if (!open) throw gone;"],
		[
			"a skipped turn of a loop",
			"for (const a of b) {\nif (!a) continue;\nwrite();\n}",
			"if (!a) continue;",
		],
		[
			"a block that ends by leaving",
			"if (!open) {\nclose();\nreturn;\n}\nwrite();",
			"if (!open) {",
		],
		[
			"the first of two in a row",
			"if (!open) return;\nif (full) return;\n\nwrite();",
			"if (!open) return;",
		],
		[
			"one a comment follows",
			"if (!open) return;\n// Saved above.\nwrite();",
			"if (!open) return;",
		],
		[
			"one inside a switch",
			"switch (kind) {\ncase 1:\nif (!open) return;\nwrite();\n}",
			"if (!open) return;",
		],
	])("names %s with code right under it", (_, body, named) => {
		const source = `function save() {\n${body}\n}`;

		expect(crowdedEarlyReturns(new Map([["save.ts", source]]))).toEqual([
			`save.ts: ${named}`,
		]);
	});

	it.each([
		["a blank line follows", "if (!open) return;\n\nwrite();"],
		["a remark ends its line", "if (!open) return; // closed\n\nwrite();"],
		["nothing follows it", "if (!open) return;"],
		["the code goes on after it", "if (!open) close();\nwrite();"],
		["an else follows it", "if (!open) return;\nelse write();\nclose();"],
	])("passes one where %s", (_, body) => {
		const source = `function save() {\n${body}\n}`;

		expect(crowdedEarlyReturns(new Map([["save.ts", source]]))).toEqual([]);
	});

	it("reads the script of a component", () => {
		const script = "if (!open) return;\nwrite();";
		const component = `<script lang="ts">\nfunction save() {\n${script}\n}\n</script>\n<p>if</p>`;

		expect(crowdedEarlyReturns(new Map([["Save.svelte", component]]))).toEqual([
			"Save.svelte: if (!open) return;",
		]);
	});
});

describe("the TypeScript code", () => {
	it("breaks after every early return", () => {
		const sources = new Map(
			repositoryFiles()
				.filter((path) => /^[^/]*\.ts$|^(src|scripts|tests)\//.test(path))
				.filter((path) => /\.(ts|svelte)$/.test(path))
				.map((path) => [path, readFileSync(path, "utf8")]),
		);

		expect(crowdedEarlyReturns(sources)).toEqual([]);
	});
});
