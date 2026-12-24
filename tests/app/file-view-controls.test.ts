import { afterEach, expect, it } from "vitest";
import { iconButton, pressIconButton } from "./drivers/dom.js";
import { type RepoSpec, setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";

const FILE = "src/value.ts";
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

async function collapseAndExpand(owner: ParentNode) {
	await waitFor("the expanded file row", () =>
		owner.querySelector(`[role="treeitem"][data-path="${FILE}"]`),
	);
	const collapse = await iconButton("Collapse all directories", owner);
	collapse.click();
	const expand = await iconButton("Expand all directories", owner);
	expect(expand).toBe(collapse);
	expect(
		owner.querySelector(`[role="treeitem"][data-path="${FILE}"]`),
	).toBeNull();

	expand.click();
	expect(await iconButton("Collapse all directories", owner)).toBe(expand);
	expect(
		owner.querySelector(`[role="treeitem"][data-path="${FILE}"]`),
	).not.toBeNull();
}

async function switchToListAndBack(owner: ParentNode) {
	await pressIconButton("Switch to list view", owner);
	await waitFor("the file in list view", () =>
		owner.querySelector(`[role="option"][data-path="${FILE}"]`),
	);

	await pressIconButton("Switch to tree view", owner);
	await waitFor("the expanded file after switching to tree view", () =>
		owner.querySelector(`[role="treeitem"][data-path="${FILE}"]`),
	);
}

it("opens every folder when selecting a commit in tree view", async () => {
	const app = await setup({ repo: REPO });
	await app.repo.open();
	await app.repo.selectCommit("Update value");
	await pressIconButton("Switch to tree view", document);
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
	await pressIconButton("Switch to tree view", document);
	await app.repo.selectCompare("Add value", "Update value");

	await collapseAndExpand(document);
	await switchToListAndBack(document);
});

it("opens the focused rebase tree expanded and supports both file views", async () => {
	const app = await setup({ repo: REPO });
	await app.repo.open();
	await pressIconButton("Switch to tree view", document);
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
