import { describe, expect, it } from "vitest";
import { codeFile } from "./code-files.js";
import { crowdedStatements, unbrokenBodies } from "./paragraph-breaks.js";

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

			expect(crowdedStatements([codeFile("save.ts", { source })])).toEqual([
				expect.stringContaining(`: ${named}`),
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

			expect(crowdedStatements([codeFile("save.ts", { source })])).toEqual([]);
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

			expect(crowdedStatements([codeFile("save.ts", { source })])).toEqual([
				expect.stringContaining(`: ${named}`),
			]);
		});

		it("names what stands over the result of a callback", () => {
			const source = "save(() => {\nopen();\nwrite();\nreturn a;\n});";

			expect(crowdedStatements([codeFile("save.ts", { source })])).toEqual([
				"save.ts:3: write();",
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

			expect(crowdedStatements([codeFile("save.ts", { source })])).toEqual([]);
		});
	});

	it("reads the script of a component", () => {
		const script = "if (!open) return;\nwrite();";
		const component = `<script lang="ts">\nfunction save() {\n${script}\n}\n</script>\n<p>if</p>`;

		expect(
			crowdedStatements([codeFile("Save.svelte", { source: component })]),
		).toEqual(["Save.svelte:3: if (!open) return;"]);
	});
});

describe(unbrokenBodies, () => {
	const named = "const a = b();";
	const acting = "open(a);\nwrite(a);\nclose(a);";

	it("names a long body whose values and effects stand in one block", () => {
		const source = `function save() {\n${named}\n${acting}\nshut();\n}`;

		expect(unbrokenBodies([codeFile("save.ts", { source })])).toEqual([
			"save.ts:1",
		]);
	});

	it("names a long callback in one block", () => {
		const source = `save(\n() => {\n${named}\n${acting}\nshut();\n});`;

		expect(unbrokenBodies([codeFile("save.ts", { source })])).toEqual([
			"save.ts:2",
		]);
	});

	it.each([
		["an empty line parts it", `${named}\n\n${acting}\nshut();`],
		["it is short", `${named}\n${acting}`],
		["it only acts", `${acting}\nshut();\nleave();`],
		[
			"it only names values",
			"const a = 1;\nconst b = 2;\nconst c = 3;\nconst d = 4;\nconst e = 5;",
		],
	])("passes a body where %s", (_, body) => {
		const source = `function save() {\n${body}\n}`;

		expect(unbrokenBodies([codeFile("save.ts", { source })])).toEqual([]);
	});
});
