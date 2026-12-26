import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { importsIn } from "./folder-rings.js";
import { helpersOfOneFeature } from "./one-feature-helpers.js";
import { repositoryFiles } from "./repository-files.js";

const NAMED_BY_AN_AGENT_RULE = "graph-render.ts belongs to graph";

describe("the test helpers several features share", () => {
	it("are the ones at the root of their folder", () => {
		const imports = repositoryFiles()
			.filter((path) => /^(?:src|tests|scripts)\/.*\.(?:ts|svelte)$/.test(path))
			.flatMap((path) =>
				importsIn(path, { source: readFileSync(path, "utf8") }),
			);

		expect(helpersOfOneFeature(imports)).toEqual([NAMED_BY_AN_AGENT_RULE]);
	});
});

describe(helpersOfOneFeature, () => {
	const imported = "src/__tests__/helpers/open-rows.js";

	it("names a helper that only one feature's tests read", () => {
		const imports = [
			{ importer: "src/lib/diff/rows.test.ts", imported },
			{ importer: "src/components/diff/Rows.test.ts", imported },
		];

		expect(helpersOfOneFeature(imports)).toEqual([
			"open-rows.ts belongs to diff",
		]);
	});

	it("names a helper that only the app's own tests read", () => {
		const imports = [{ importer: "src/App.tabs.test.ts", imported }];

		expect(helpersOfOneFeature(imports)).toEqual([
			"open-rows.ts belongs to app",
		]);
	});

	it("names a helper that only a feature's helpers read", () => {
		const imports = [
			{ importer: "src/__tests__/helpers/diff/shown-diff.ts", imported },
		];

		expect(helpersOfOneFeature(imports)).toEqual([
			"open-rows.ts belongs to diff",
		]);
	});

	it.each([
		["two features", "src/lib/graph/lanes.test.ts"],
		["another shared helper", "src/__tests__/helpers/open-app.ts"],
		["a test of what the features share", "src/lib/dialog.test.ts"],
		["another suite", "tests/app/tabs.test.ts"],
	])("passes a helper that %s reads as well", (_, importer) => {
		const imports = [
			{ importer: "src/lib/diff/rows.test.ts", imported },
			{ importer, imported },
		];

		expect(helpersOfOneFeature(imports)).toEqual([]);
	});

	it("passes a helper that is in its feature's folder", () => {
		const imports = [
			{
				importer: "src/lib/diff/rows.test.ts",
				imported: "src/__tests__/helpers/diff/open-rows.js",
			},
		];

		expect(helpersOfOneFeature(imports)).toEqual([]);
	});
});
