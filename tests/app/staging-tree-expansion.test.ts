import { afterEach, expect, it } from "vitest";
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

function button(label: string) {
	return waitFor(label, () =>
		document.querySelector<HTMLButtonElement>(
			`[aria-label="${label}"]:enabled`,
		),
	);
}

function section(kind: "staged" | "unstaged") {
	return document.querySelector(`[data-testid="staging-${kind}-section"]`);
}

function visibleFiles(kind: "staged" | "unstaged") {
	return Array.from(
		section(kind)?.querySelectorAll('[role="treeitem"][data-path]') ?? [],
		(row) => row.getAttribute("data-path"),
	);
}

afterEach(teardown);

it("opens every work-in-progress folder when returning from commit details in tree view", async () => {
	const app = await setup({ repo: REPO });
	await app.repo.open();
	await app.repo.selectCommit(COMMIT);
	(await button("Switch to tree view")).click();

	await app.staging.open();
	await button("Stage all changes");

	expect(visibleFiles("unstaged")).toEqual([NESTED_FILE, FILE]);
});

it("keeps folders open when staging and unstaging all files into an empty section", async () => {
	const app = await setup({ repo: REPO });
	await app.repo.open();
	await app.repo.selectCommit(COMMIT);
	(await button("Switch to tree view")).click();
	await app.staging.open();
	await button("Stage all changes");
	await app.staging.collapseDirectories();
	(await button("Expand all directories")).click();

	await app.staging.stageEverything();

	expect(visibleFiles("staged")).toEqual([NESTED_FILE, FILE]);
	(await button("Unstage all")).click();
	await button("Stage all changes");

	expect(visibleFiles("unstaged")).toEqual([NESTED_FILE, FILE]);
});

it("keeps an empty staging section in the shared collapsed state when it receives files", async () => {
	const app = await setup({ repo: REPO });
	await app.repo.open();
	await app.staging.open();
	await app.staging.switchToTreeView();
	await app.staging.collapseDirectories();
	await button("Expand all directories");

	await app.staging.stageEverything();

	expect(visibleFiles("staged")).toEqual([]);
	(await button("Expand all directories")).click();
	await button("Collapse all directories");
	expect(visibleFiles("staged")).toEqual([NESTED_FILE, FILE]);
});

it("shares a folder's expansion while it appears as a compressed path in the other section", async () => {
	const app = await setup({ repo: REPO });
	await app.repo.open();
	await app.staging.open();
	await app.staging.switchToTreeView();
	await app.staging.stageFile(NESTED_FILE);
	const stagedFolder = await waitFor(
		"the open src/lib folder",
		() =>
			section("staged")?.querySelector<HTMLElement>(
				'[role="treeitem"][aria-expanded="true"]',
			) ?? null,
	);
	stagedFolder.click();
	await button("Expand all directories");
	expect(visibleFiles("unstaged")).toEqual([FILE]);
	expect(visibleFiles("staged")).toEqual([]);
	stagedFolder.click();
	await button("Collapse all directories");

	const unstagedFolder = await waitFor(
		"the open src folder",
		() =>
			section("unstaged")?.querySelector<HTMLElement>(
				'[role="treeitem"][aria-expanded="true"]',
			) ?? null,
	);

	unstagedFolder.click();
	await button("Expand all directories");

	expect(visibleFiles("unstaged")).toEqual([]);
	expect(visibleFiles("staged")).toEqual([]);
	stagedFolder.click();
	await button("Collapse all directories");
	expect(visibleFiles("unstaged")).toEqual([FILE]);
	expect(visibleFiles("staged")).toEqual([NESTED_FILE]);
});
