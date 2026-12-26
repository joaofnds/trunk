import { testDiff } from "./diff-panel-files.js";
import type { FakeWorkingTree } from "./fake-working-tree.svelte.js";
import { showDiff } from "./shown-diff.js";

export const showWork = (
	tree: FakeWorkingTree,
	kind: "unstaged" | "staged" | "commit",
	file = testDiff,
) =>
	showDiff({
		file: file,
		kind,
		repoPath: "/test/repo",
		workingTree: tree,
	});
