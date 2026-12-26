import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { branchingTests } from "./branching-tests.js";
import { repositoryFiles } from "./repository-files.js";

describe(branchingTests, () => {
	it.each([
		"if (saved) expect(file).toBe(text);",
		"saved ? text : empty",
		"switch (key) {}",
		"try {} finally {}",
		"for (const key of keys) press(key);",
		"for (const key in keys) press(key);",
		"while (open()) close();",
		"do close(); while (open());",
	])("names %s in the body of a test", (branch) => {
		const source = `it("saves", async () => {\n\t${branch}\n});`;

		expect(branchingTests(new Map([["a.test.ts", source]]))).toEqual([
			`a.test.ts: ${branch}`,
		]);
	});

	it.each([
		["a listed case", 'it.each(["a", "b"])("saves %s", (key) => {', "});"],
		[
			"a group",
			'describe("saving", () => {\n\tit("saves", () => {',
			"});\n});",
		],
		[
			"a function inside",
			'it("saves", () => {\n\tconst act = () => {',
			"};\n});",
		],
	])("names a branch in the body of %s", (_, opening, closing) => {
		const source = `${opening}\n\t\tif (key) press(key);\n\t${closing}`;

		expect(branchingTests(new Map([["a.test.ts", source]]))).toEqual([
			"a.test.ts: if (key) press(key);",
		]);
	});

	it.each([
		[
			"a counted loop, which repeats a step",
			'it("saves", () => {\n\tfor (let i = 0; i < 3; i++) press(key);\n});',
		],
		[
			"a branch that chooses which tests there are",
			'if (mac) {\n\tit("saves", () => {});\n}',
		],
		["a branch in a helper", "function press(key) {\n\tif (key) fire(key);\n}"],
	])("passes %s", (_, source) => {
		expect(branchingTests(new Map([["a.test.ts", source]]))).toEqual([]);
	});
});

describe("the tests", () => {
	it("hold no branch and no loop over rows", () => {
		const sources = new Map(
			repositoryFiles()
				.filter((path) => path.endsWith(".test.ts"))
				.map((path) => [path, readFileSync(path, "utf8")]),
		);

		expect(branchingTests(sources)).toEqual([]);
	});
});
