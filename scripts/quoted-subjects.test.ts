import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { quotedSubjects } from "./quoted-subjects.js";
import { repositoryFiles } from "./repository-files.js";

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
			const sources = new Map([["save.test.ts", `${imported}\n${group}`]]);

			expect(quotedSubjects(sources)).toEqual(["save.test.ts: save"]);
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

			expect(quotedSubjects(new Map([[path, source]]))).toEqual([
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
		expect(quotedSubjects(new Map([["save.test.ts", source]]))).toEqual([]);
	});
});

describe("the tests", () => {
	it("title no group with the quoted name of what it tests", () => {
		const sources = new Map(
			repositoryFiles()
				.filter((path) => path.endsWith(".test.ts"))
				.map((path) => [path, readFileSync(path, "utf8")]),
		);

		expect(quotedSubjects(sources)).toEqual([]);
	});
});
