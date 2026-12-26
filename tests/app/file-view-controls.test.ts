import { afterEach, expect, it } from "vitest";
import { iconButton, pressIconButton } from "./drivers/dom.js";
import { type RepoSpec, setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";
import {
	collapseAndExpand,
	FILE,
	switchToListAndBack,
} from "./histories/file-view-switches.js";

const NESTED_FILE = "src/detail/example.ts";
const REPO: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: "export const value = 1;\n" },
		{ step: "file", path: NESTED_FILE, content: "export const example = 1;\n" },
		{ step: "file", path: "README.md", content: "Value example\n" },
		{ step: "commit", message: "Add value" },
		{ step: "file", path: FILE, content: "export const value = 2;\n" },
		{ step: "commit", message: "Update value" },
	],
};

afterEach(teardown);

it("opens every folder when selecting a commit in tree view", async () => {
	const app = await setup({ repo: REPO });
	await app.repo.open();
	await app.repo.selectCommit("Update value");
	await pressIconButton("Tree view", document);
	await pressIconButton("Collapse all directories", document);
	await iconButton("Expand all directories", document);

	await app.repo.selectCommit("Add value");

	expect(
		document.querySelector(
			`[data-testid="commit-detail"] [role="treeitem"][data-path="${NESTED_FILE}"]`,
		),
	).not.toBeNull();
});

it("opens the comparison tree expanded and supports both file views", async () => {
	const app = await setup({ repo: REPO });
	await app.repo.open();
	await pressIconButton("Tree view", document);
	await app.repo.selectCompare("Add value", "Update value");

	await collapseAndExpand(document);
	await switchToListAndBack(document);
});

it("opens the focused rebase tree expanded and supports both file views", async () => {
	const app = await setup({ repo: REPO });
	await app.repo.open();
	await pressIconButton("Tree view", document);
	await app.repo.selectCommit("Add value");
	await app.repo.contextMenu("Add value");
	app.contextMenu.choose("Interactive Rebase...");
	await app.rebaseEditor.focus("Update value");
	const rebase = await waitFor("the interactive rebase pane", () =>
		document.querySelector('section[aria-label="Interactive rebase"]'),
	);
	await collapseAndExpand(rebase);
	await switchToListAndBack(rebase);
});
