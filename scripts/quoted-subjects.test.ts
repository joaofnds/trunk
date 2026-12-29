import { describe, expect, it } from "vitest";
import { codeFile } from "./code-files.js";
import { quotedSubjects } from "./quoted-subjects.js";

describe(quotedSubjects, () => {
	it.each([
		['import { save } from "./save.js";', 'describe("save", () => {});'],
		['import save from "./save.js";', 'describe("save", () => {});'],
		['import { a as save } from "./a.js";', 'describe("save", () => {});'],
		[
			'import { save } from "./save.js";',
			'describe.skipIf(mac)("save", () => {});',
		],
		[
			'import { save } from "./save.js";',
			'describe("the file", () => {\n\tdescribe("save", () => {});\n});',
		],
	])(
		"names a group titled with the name of what it imports: %s %s",
		(imported, group) => {
			const source = `${imported}\n${group}`;

			expect(quotedSubjects([codeFile("save.test.ts", { source })])).toEqual([
				"save.test.ts: save",
			]);
		},
	);

	it.each([
		[
			"what it imports",
			"a.test.ts",
			'import SaveBar from "./SaveBar.svelte";\n',
		],
		["the file it tests", "src/SaveBar.closing.test.ts", ""],
	])(
		"names a group whose title opens on the name of %s",
		(_, path, imported) => {
			const source = `${imported}describe("SaveBar on closing", () => {});`;

			expect(quotedSubjects([codeFile(path, { source })])).toEqual([
				`${path}: SaveBar on closing`,
			]);
		},
	);

	it.each([
		[
			"takes the symbol",
			'import { save } from "./save.js";\ndescribe(save, () => {});',
		],
		[
			"says something else",
			'import { save } from "./save.js";\ndescribe("a save", () => {});',
		],
		[
			"opens on a word that is also a plain name",
			'import { save } from "./save.js";\ndescribe("save again", () => {});',
		],
		[
			"names a type",
			'import type { Save } from "./save.js";\ndescribe("Save", () => {});',
		],
		[
			"names a type imported beside a value",
			'import { save, type Save } from "./save.js";\ndescribe("Save", () => {});',
		],
	])("passes a group that %s", (_, source) => {
		expect(quotedSubjects([codeFile("save.test.ts", { source })])).toEqual([]);
	});
});
