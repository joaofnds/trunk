import { describe, expect, it } from "vitest";
import { codeFile } from "./code-files.js";
import { unnamedSubjects } from "./unnamed-subjects.js";

const COMPONENTS = new Set(["src/SaveBar.svelte"]);

describe(unnamedSubjects, () => {
	it.each([
		'it("saves", () => {})',
		'it.each(["a", "b"])("saves %s", () => {})',
		'test("saves", () => {})',
	])("names a test in no group: %s", (source) => {
		const files = [codeFile("src/save.test.ts", { source })];

		expect(unnamedSubjects(files, COMPONENTS)).toEqual([
			`src/save.test.ts: ${source}`,
		]);
	});

	it.each([
		["src/SaveBar.test.ts", 'describe("the save button", () => {})'],
		["src/SaveBar.closing.test.ts", 'describe("closing", () => {})'],
		["src/SaveBar.test.ts", "describe(saveBar, () => {})"],
		["src/SaveBar.test.ts", 'describe.each(["a"])("in %s", () => {})'],
	])(
		"names a group that leaves out the component its file is named after: %s %s",
		(path, source) => {
			expect(unnamedSubjects([codeFile(path, { source })], COMPONENTS)).toEqual(
				[`${path}: ${source}`],
			);
		},
	);

	it.each([
		[
			"a group that takes the component",
			"src/SaveBar.closing.test.ts",
			'describe(SaveBar, () => {\n\tdescribe("closing", () => {\n\t\tit("saves", () => {});\n\t});\n});',
		],
		[
			"a titled group in a file no component is beside",
			"src/lib/SaveBar.test.ts",
			'describe("saving", () => {\n\tit("saves", () => {});\n});',
		],
		[
			"a hook outside the groups",
			"src/SaveBar.test.ts",
			"beforeEach(() => {});",
		],
	])("passes %s", (_, path, source) => {
		expect(unnamedSubjects([codeFile(path, { source })], COMPONENTS)).toEqual(
			[],
		);
	});
});
