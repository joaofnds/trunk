import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { crowdedStatements } from "./paragraph-breaks.js";
import { repositoryFiles } from "./repository-files.js";

describe(crowdedStatements, () => {
	describe("early returns", () => {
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
				"a switch with a case that returns",
				"switch (kind) {\ncase 1:\nreturn;\n}\nwrite();",
				"switch (kind) {",
			],
			[
				"a try whose catch returns",
				"try {\nopen();\n} catch {\nreturn;\n}\nwrite();",
				"try {",
			],
			[
				"one inside a switch",
				"switch (kind) {\ncase 1:\nif (!open) return;\nwrite();\n}",
				"if (!open) return;",
			],
		])("names %s with code right under it", (_, body, named) => {
			const source = `function save() {\n${body}\n}`;

			expect(crowdedStatements(new Map([["save.ts", source]]))).toEqual([
				`save.ts: ${named}`,
			]);
		});

		it.each([
			["a blank line follows", "if (!open) return;\n\nwrite();"],
			["a remark ends its line", "if (!open) return; // closed\n\nwrite();"],
			["nothing follows it", "if (!open) return;"],
			["the code goes on after it", "if (!open) close();\nwrite();"],
			[
				"a switch goes on in every case",
				"switch (kind) {\ncase 1:\nopen();\nbreak;\n}\nwrite();",
			],
			["a catch goes on", "try {\nopen();\n} catch {\nclose();\n}\nwrite();"],
			["an else follows it", "if (!open) return;\nelse write();\nclose();"],
		])("passes one where %s", (_, body) => {
			const source = `function save() {\n${body}\n}`;

			expect(crowdedStatements(new Map([["save.ts", source]]))).toEqual([]);
		});
	});

	describe("results", () => {
		it.each([
			[
				"a result right under the code",
				"open();\nwrite();\nreturn a;",
				"write();",
			],
			[
				"a result a comment stands over",
				"open();\nwrite();\n// Saved above.\nreturn a;",
				"write();",
			],
			[
				"a result right under an early return",
				"open();\nif (!a) return b;\nreturn a;",
				"if (!a) return b;",
			],
		])("names what stands over %s", (_, body, named) => {
			const source = `function save() {\n${body}\n}`;

			expect(crowdedStatements(new Map([["save.ts", source]]))).toEqual([
				`save.ts: ${named}`,
			]);
		});

		it("names what stands over the result of a callback", () => {
			const source = "save(() => {\nopen();\nwrite();\nreturn a;\n});";

			expect(crowdedStatements(new Map([["save.ts", source]]))).toEqual([
				"save.ts: write();",
			]);
		});

		it.each([
			["an empty line stands over it", "open();\nwrite();\n\nreturn a;"],
			["the body has one other statement", "write();\nreturn a;"],
			["the body has no result", "open();\nwrite();\nclose();"],
			[
				"it ends a block inside the body",
				"if (a) {\nopen();\nwrite();\nreturn a;\n}",
			],
		])("passes one where %s", (_, body) => {
			const source = `function save() {\n${body}\n}`;

			expect(crowdedStatements(new Map([["save.ts", source]]))).toEqual([]);
		});
	});

	it("reads the script of a component", () => {
		const script = "if (!open) return;\nwrite();";
		const component = `<script lang="ts">\nfunction save() {\n${script}\n}\n</script>\n<p>if</p>`;

		expect(crowdedStatements(new Map([["Save.svelte", component]]))).toEqual([
			"Save.svelte: if (!open) return;",
		]);
	});
});

describe("the TypeScript code", () => {
	it("breaks after every early return and before every result", () => {
		const sources = new Map(
			repositoryFiles()
				.filter((path) => /^[^/]*\.ts$|^(src|scripts|tests)\//.test(path))
				.filter((path) => /\.(ts|svelte)$/.test(path))
				.map((path) => [path, readFileSync(path, "utf8")]),
		);

		expect(crowdedStatements(sources)).toEqual([]);
	});
});
