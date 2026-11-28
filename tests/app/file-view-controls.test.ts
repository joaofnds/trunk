import { afterEach, expect, it } from "vitest";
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

function control(owner: ParentNode, label: string) {
	return waitFor(label, () =>
		owner.querySelector<HTMLButtonElement>(
			`button[aria-label="${label}"]:enabled`,
		),
	);
}

async function collapseAndExpand(owner: ParentNode) {
	await waitFor("the expanded file row", () =>
		owner.querySelector(`[role="treeitem"][data-path="${FILE}"]`),
	);
	const collapse = await control(owner, "Collapse all directories");
	collapse.click();
	const expand = await control(owner, "Expand all directories");
	expect(expand).toBe(collapse);
	expect(
		owner.querySelector(`[role="treeitem"][data-path="${FILE}"]`),
	).toBeNull();

	expand.click();
	expect(await control(owner, "Collapse all directories")).toBe(expand);
	expect(
		owner.querySelector(`[role="treeitem"][data-path="${FILE}"]`),
	).not.toBeNull();
}

async function switchToListAndBack(owner: ParentNode) {
	(await control(owner, "Switch to list view")).click();
	await waitFor("the file in list view", () =>
		owner.querySelector(`[role="option"][data-path="${FILE}"]`),
	);

	(await control(owner, "Switch to tree view")).click();
	await waitFor("the expanded file after switching to tree view", () =>
		owner.querySelector(`[role="treeitem"][data-path="${FILE}"]`),
	);
}

it("opens every folder when selecting a commit in tree view", async () => {
	const app = await setup({ repo: REPO });
	await app.repo.open();
	await app.repo.selectCommit("Update value");
	(await control(document, "Switch to tree view")).click();
	(await control(document, "Collapse all directories")).click();
	await control(document, "Expand all directories");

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
	(await control(document, "Switch to tree view")).click();
	await app.repo.selectCompare("Add value", "Update value");

	await collapseAndExpand(document);
	await switchToListAndBack(document);
});

it("opens the focused rebase tree expanded and supports both file views", async () => {
	const app = await setup({ repo: REPO });
	await app.repo.open();
	(await control(document, "Switch to tree view")).click();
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
