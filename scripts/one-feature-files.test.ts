import { describe, expect, it } from "vitest";
import { importsUnder } from "./folder-rings.js";
import { filesOfOneFeature } from "./one-feature-files.js";

const NAMED_BY_AN_AGENT_RULE = "lib/markdown.ts belongs to diff";

describe("the files several features share", () => {
	it("are the ones at a root", () => {
		expect(filesOfOneFeature(importsUnder("src"))).toEqual([
			NAMED_BY_AN_AGENT_RULE,
		]);
	});
});

describe(filesOfOneFeature, () => {
	it("names a file whose readers are all in one feature", () => {
		const imports = [
			{ importer: "lib/review/drafts.ts", imported: "lib/draft-text.js" },
			{
				importer: "components/review/Editor.svelte",
				imported: "lib/draft-text.js",
			},
		];

		expect(filesOfOneFeature(imports)).toEqual([
			"lib/draft-text.ts belongs to review",
		]);
	});

	it("names a component whose readers are all in one feature", () => {
		const imports = [
			{
				importer: "components/diff/DiffPanel.svelte",
				imported: "components/Credit.svelte",
			},
		];

		expect(filesOfOneFeature(imports)).toEqual([
			"components/Credit.svelte belongs to diff",
		]);
	});

	it("passes a file that two features read", () => {
		const imports = [
			{ importer: "lib/review/drafts.ts", imported: "lib/plural.js" },
			{ importer: "lib/diff/counts.ts", imported: "lib/plural.js" },
		];

		expect(filesOfOneFeature(imports)).toEqual([]);
	});

	it("passes a file that another file at a root reads", () => {
		const imports = [
			{ importer: "lib/review/menu.ts", imported: "lib/native-menu.js" },
			{ importer: "lib/dialog.ts", imported: "lib/native-menu.js" },
			{ importer: "App.svelte", imported: "lib/window-state.js" },
		];

		expect(filesOfOneFeature(imports)).toEqual([]);
	});

	it("passes a file that is in its feature", () => {
		const imports = [
			{ importer: "lib/review/drafts.ts", imported: "lib/review/words.js" },
		];

		expect(filesOfOneFeature(imports)).toEqual([]);
	});
});
