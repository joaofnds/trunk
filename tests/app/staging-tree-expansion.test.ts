import { afterEach, expect, it } from "vitest";
import { iconButton, pressIconButton } from "./drivers/dom.js";
import { type RepoSpec, setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";

const FILE = "src/value.ts";
const NESTED_FILE = "src/lib/example.ts";
const COMMIT = "Add the example";
const REPO: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: "export const value = 1;\n" },
		{ step: "file", path: NESTED_FILE, content: "export const example = 1;\n" },
		{ step: "commit", message: COMMIT },
		{ step: "file", path: FILE, content: "export const value = 2;\n" },
		{ step: "file", path: NESTED_FILE, content: "export const example = 2;\n" },
	],
};

function section(kind: "staged" | "unstaged") {
	return document.querySelector(`[data-testid="staging-${kind}-section"]`);
}

function visibleFiles(kind: "staged" | "unstaged") {
	return Array.from(
		section(kind)?.querySelectorAll('[role="treeitem"][data-path]') ?? [],
		(row) => row.getAttribute("data-path"),
	);
}

async function pressFolder(kind: "staged" | "unstaged", expanded: boolean) {
	const folder = await waitFor(
		`the ${expanded ? "open" : "closed"} folder in ${kind}`,
		() =>
			section(kind)?.querySelector<HTMLElement>(
				`[role="treeitem"][aria-expanded="${expanded}"]`,
			) ?? null,
	);
	folder.click();
}

afterEach(teardown);

it("opens every work-in-progress folder when returning from commit details in tree view", async () => {
	const app = await setup({ repo: REPO });
	await app.repo.open();
	await app.repo.selectCommit(COMMIT);
	await pressIconButton("Switch to tree view", document);

	await app.staging.open();
	await iconButton("Stage all changes", document);

	expect(visibleFiles("unstaged")).toEqual([NESTED_FILE, FILE]);
});

it("keeps folders open when staging and unstaging all files into an empty section", async () => {
	const app = await setup({ repo: REPO });
	await app.repo.open();
	await app.repo.selectCommit(COMMIT);
	await pressIconButton("Switch to tree view", document);
	await app.staging.open();
	await iconButton("Stage all changes", document);
	await app.staging.collapseDirectories();
	await pressIconButton("Expand all directories", document);

	await app.staging.stageEverything();

	expect(visibleFiles("staged")).toEqual([NESTED_FILE, FILE]);
	await pressIconButton("Unstage all", document);
	await iconButton("Stage all changes", document);

	expect(visibleFiles("unstaged")).toEqual([NESTED_FILE, FILE]);
});

it("keeps an empty staging section in the shared collapsed state when it receives files", async () => {
	const app = await setup({ repo: REPO });
	await app.repo.open();
	await app.staging.open();
	await app.staging.switchToTreeView();
	await app.staging.collapseDirectories();
	await iconButton("Expand all directories", document);

	await app.staging.stageEverything();

	expect(visibleFiles("staged")).toEqual([]);
	await pressIconButton("Expand all directories", document);
	await iconButton("Collapse all directories", document);
	expect(visibleFiles("staged")).toEqual([NESTED_FILE, FILE]);
});

it("keeps folders closed when the saved file view arrives after they were closed", async () => {
	const app = await setup({ repo: REPO });
	const release = app.holdPrefsGet("tree_view_enabled");
	await app.repo.open();
	await app.staging.open();
	await app.staging.switchToTreeView();
	await app.staging.collapseDirectories();
	await iconButton("Expand all directories", document);

	release();
	await app.settled();

	expect(visibleFiles("unstaged")).toEqual([]);
});

it("shares a folder's expansion while it appears as a compressed path in the other section", async () => {
	const app = await setup({ repo: REPO });
	await app.repo.open();
	await app.staging.open();
	await app.staging.switchToTreeView();
	await app.staging.stageFile(NESTED_FILE);

	await pressFolder("staged", true);
	await iconButton("Expand all directories", document);
	expect(visibleFiles("unstaged")).toEqual([FILE]);
	expect(visibleFiles("staged")).toEqual([]);
	await pressFolder("staged", false);
	await iconButton("Collapse all directories", document);

	await pressFolder("unstaged", true);
	await iconButton("Expand all directories", document);

	expect(visibleFiles("unstaged")).toEqual([]);
	expect(visibleFiles("staged")).toEqual([]);
	await pressFolder("staged", false);
	await iconButton("Collapse all directories", document);
	expect(visibleFiles("unstaged")).toEqual([FILE]);
	expect(visibleFiles("staged")).toEqual([NESTED_FILE]);
});
