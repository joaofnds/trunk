import { afterEach, expect, it } from "vitest";
import { git } from "./harness/git.js";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";
import { ADDED, DRAFTED, MOVED } from "./histories/renamed-file.js";

afterEach(teardown);

const MOVED_UNCOMMITTED: RepoSpec = {
	steps: [
		{ step: "file", path: "src/util.ts", content: `${ADDED.join("\n")}\n` },
		{ step: "commit", message: "add util" },
		{ step: "removeFile", path: "src/util.ts" },
		{
			step: "file",
			path: "src/math-util.ts",
			content: `${MOVED.join("\n")}\n`,
		},
	],
};

const WITH_A_NOTE: RepoSpec = {
	steps: [
		{ step: "file", path: "src/util.ts", content: `${ADDED.join("\n")}\n` },
		{ step: "commit", message: "add util" },
		{ step: "file", path: "notes.txt", content: "to do\n" },
	],
};

const DRAFTED_WITH_A_NOTE: RepoSpec = {
	steps: [
		...DRAFTED.steps,
		{ step: "file", path: "notes.txt", content: "to do\n" },
	],
};

it("ends a draft's history with Escape on the draft's diff", async () => {
	const app = await setup({ repo: DRAFTED });
	await app.repo.open();
	await app.staging.open();
	await app.staging.openFile("src/math-util.ts");
	await app.fileHistory.pressFromDiff();

	await app.fileHistory.escape();

	expect(app.diffPane.selectedPath()).toBe("src/math-util.ts");
});

it("keeps a file's history open in its diff as the file is staged", async () => {
	const app = await setup({ repo: DRAFTED });
	await app.repo.open();
	await app.staging.open();
	await app.staging.openFile("src/math-util.ts");
	await app.fileHistory.pressFromDiff();
	await app.fileHistory.changes();

	await app.staging.stageEverything();

	await expect
		.poll(() => app.staging.stagingActions())
		.toContain("Unstage file");
	await expect.poll(() => app.fileHistory.fromDiffPressed()).toBe(true);
	expect(app.fileHistory.marked()).toEqual(["Uncommitted changes"]);
});

it("lists the history of a moved file once staging shows where it came from", async () => {
	const app = await setup({ repo: MOVED_UNCOMMITTED });
	await app.repo.open();
	await app.staging.open();
	await app.staging.openFile("src/math-util.ts");
	await app.fileHistory.pressFromDiff();
	await app.fileHistory.says();

	await app.staging.stageEverything();
	await app.events.externalChange(app.repo.path);
	app.elapse();

	expect(await app.fileHistory.changes()).toEqual([
		{ summary: "add util", event: "Added", path: "src/util.ts" },
	]);
});

it("adds the commit made of a staged file to the history open beside it", async () => {
	const app = await setup({ repo: DRAFTED });
	await app.repo.open();
	await app.staging.open();
	await app.staging.stageFile("src/math-util.ts");
	await app.staging.openStagedFile("src/math-util.ts");
	await app.fileHistory.pressFromDiff();
	await app.fileHistory.summaries();

	await app.staging.commit("draft the first value");

	await expect
		.poll(() => app.fileHistory.summaries())
		.toEqual([
			"draft the first value",
			"scale the last value",
			"rename a file and edit one line",
			"add util",
		]);
});

it("keeps a file's history open in its diff once a terminal committed another file", async () => {
	const app = await setup({ repo: DRAFTED_WITH_A_NOTE });
	await app.repo.open();
	await app.staging.open();
	await app.staging.openFile("src/math-util.ts");
	await app.fileHistory.pressFromDiff();
	await app.fileHistory.summaries();

	git(app.repo.path, ["add", "notes.txt"]);
	git(app.repo.path, ["commit", "-m", "add the notes"]);
	await app.events.externalChange(app.repo.path);
	app.elapse();
	await expect
		.poll(() => app.staging.unstagedFiles())
		.toEqual(["M math-util.ts src"]);

	expect(app.fileHistory.fromDiffPressed()).toBe(true);
	expect(await app.fileHistory.summaries()).toEqual([
		"scale the last value",
		"rename a file and edit one line",
		"add util",
	]);
});

it("lists a working-tree file's history from its menu in the changed files", async () => {
	const app = await setup({ repo: DRAFTED });
	await app.repo.open();
	await app.staging.open();
	await app.staging.unstagedFileContextMenu("src/math-util.ts");

	app.contextMenu.choose("Show File History");

	const changes = await app.fileHistory.changes();
	expect(changes.map((change) => change.summary)).toEqual([
		"scale the last value",
		"rename a file and edit one line",
		"add util",
	]);
});

it("lists a staged rename's history from its menu under the name HEAD holds", async () => {
	const app = await setup({ repo: MOVED_UNCOMMITTED });
	await app.repo.open();
	await app.staging.open();
	await app.staging.stageEverything();
	await app.staging.stagedFileContextMenu("src/math-util.ts");

	app.contextMenu.choose("Show File History");

	expect(await app.fileHistory.changes()).toEqual([
		{ summary: "add util", event: "Added", path: "src/util.ts" },
	]);
});

it("shows a staged file's history open in its diff once its menu opened it", async () => {
	const app = await setup({ repo: MOVED_UNCOMMITTED });
	await app.repo.open();
	await app.staging.open();
	await app.staging.stageEverything();
	await app.staging.stagedFileContextMenu("src/math-util.ts");
	app.contextMenu.choose("Show File History");
	await app.fileHistory.changes();

	await app.staging.openStagedFile("src/math-util.ts");

	await expect.poll(() => app.fileHistory.fromDiffPressed()).toBe(true);
});

it("lists a staged rename's history from its diff under the name HEAD holds", async () => {
	const app = await setup({ repo: MOVED_UNCOMMITTED });
	await app.repo.open();
	await app.staging.open();
	await app.staging.stageEverything();
	await app.staging.openStagedFile("src/math-util.ts");

	await app.fileHistory.pressFromDiff();

	expect(await app.fileHistory.changes()).toEqual([
		{ summary: "add util", event: "Added", path: "src/util.ts" },
	]);
});

it("says no commit holds a file git does not track yet, from its menu", async () => {
	const app = await setup({ repo: WITH_A_NOTE });
	await app.repo.open();
	await app.staging.open();
	await app.staging.unstagedFileContextMenu("notes.txt");

	app.contextMenu.choose("Show File History");

	expect(await app.fileHistory.says()).toBe(
		"Never committed. No commit holds this file yet.",
	);
});

it("says no commit holds a staged new file yet, from its menu", async () => {
	const app = await setup({ repo: WITH_A_NOTE });
	await app.repo.open();
	await app.staging.open();
	await app.staging.stageEverything();
	await app.staging.stagedFileContextMenu("notes.txt");

	app.contextMenu.choose("Show File History");

	expect(await app.fileHistory.says()).toBe(
		"Never committed. No commit holds this file yet.",
	);
});
