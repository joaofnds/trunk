import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { repositoryFiles } from "./repository-files.js";
import { pathsWithoutFiles } from "./rule-paths.js";

const files = repositoryFiles();
const rules = files.filter((path) => /^\.claude\/rules\/.*\.md$/.test(path));

describe("an agent rule", () => {
	it.each(rules)("%s loads for files that exist", (rule) => {
		const text = readFileSync(rule, "utf8");

		expect(pathsWithoutFiles(text, files)).toEqual([]);
	});
});

describe(pathsWithoutFiles, () => {
	const present = ["src/lib/diff/markdown.ts", "src/goldens/lane-01.txt"];

	it("names a file that has moved", () => {
		const rule = '---\npaths:\n  - "src/lib/markdown.ts"\n---\n# Rule\n';

		expect(pathsWithoutFiles(rule, present)).toEqual(["src/lib/markdown.ts"]);
	});

	it("names a pattern that matches nothing", () => {
		const rule = '---\npaths:\n  - "src/lib/diff/*.svelte"\n---\n';

		expect(pathsWithoutFiles(rule, present)).toEqual(["src/lib/diff/*.svelte"]);
	});

	it.each(["src/lib/diff/markdown.ts", "src/lib/**", "src/goldens"])(
		"passes %s, which holds a file",
		(path) => {
			const rule = `---\npaths:\n  - "${path}"\n---\n`;

			expect(pathsWithoutFiles(rule, present)).toEqual([]);
		},
	);

	it("leaves out a list in the rule's own text", () => {
		const rule = '---\npaths:\n  - "src/**"\n---\n\n- "gone.ts" is a name\n';

		expect(pathsWithoutFiles(rule, present)).toEqual([]);
	});
});
