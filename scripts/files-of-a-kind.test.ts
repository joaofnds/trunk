import { describe, expect, it } from "vitest";
import { filesOfAKind } from "./files-of-a-kind.js";

describe(filesOfAKind, () => {
	it.each([
		"src/lib/graph/types.ts",
		"src/lib/utils.ts",
		"src-tauri/git/src/helpers.rs",
		"src/lib/diff-utils.ts",
		"src-tauri/src/graph_helpers.rs",
	])("names %s", (path) => {
		expect(filesOfAKind([path])).toEqual([path]);
	});

	it.each([
		["a file named after what it holds", "src/lib/graph/ref-pill.ts"],
		["a name that only holds such a word", "src/lib/command-types.ts"],
		[
			"what a repository built for a test holds",
			"src-tauri/fixtures/content/nested-conflict/09-ours/utils.ts",
		],
	])("passes %s", (_, path) => {
		expect(filesOfAKind([path])).toEqual([]);
	});
});
