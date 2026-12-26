import { screen } from "@testing-library/svelte";
import type { FileDiff } from "../../../lib/command-replies.js";
import { added, removed } from "../changed-file.js";
import { hunkOf } from "../hunk-of.js";
import { repliesShown } from "../replies-shown.js";
import { testDiff } from "./diff-panel-files.js";
import type { FakeWorkingTree } from "./fake-working-tree.svelte.js";
import { showDiff } from "./shown-diff.js";

export const fileWithHunks = (...hunks: FileDiff["hunks"]): FileDiff => ({
	...testDiff,
	hunks,
});

export const rewrite = {
	...hunkOf("@@ -20,1 +20,1 @@"),
	fingerprint: "rewrite",
	lines: [removed("old twenty", 20), added("new twenty", 20)],
};

const oneHunk = fileWithHunks(rewrite);

export const showHunkWork = (
	tree: FakeWorkingTree,
	kind: "unstaged" | "staged",
	file = oneHunk,
) =>
	showDiff({
		file: file,
		kind,
		repoPath: "/test/repo",
		workingTree: tree,
	});

export const pressOnHunk = async (name: string, at: number) => {
	screen.getAllByRole("button", { name })[at].click();
	await repliesShown();
};
