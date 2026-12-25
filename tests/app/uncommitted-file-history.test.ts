import { afterEach, expect, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";
import { ADDED, DRAFTED, MOVED } from "./histories/renamed-file.js";

afterEach(teardown);

/** A file committed under one name and moved to another in the working tree,
 *  so once staged, HEAD holds it only under the name it had. */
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

/** A committed file beside a note no commit holds. */
const WITH_A_NOTE: RepoSpec = {
	steps: [
		{ step: "file", path: "src/util.ts", content: `${ADDED.join("\n")}\n` },
		{ step: "commit", message: "add util" },
		{ step: "file", path: "notes.txt", content: "to do\n" },
	],
};

/** The edited draft beside a note to commit on its own. */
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

it("reads a working-tree file's history again once the repository changed under it", async () => {
	const app = await setup({ repo: DRAFTED });
	await app.repo.open();
	await app.staging.open();
	await app.staging.openFile("src/math-util.ts");
	await app.fileHistory.pressFromDiff();
	await app.events.externalChange(app.repo.path);
	app.elapse();
	await expect.poll(() => app.fileHistory.fromDiffPressed()).toBe(false);

	await app.fileHistory.pressFromDiff();

	expect(app.fileHistory.listed()).toBe(true);
	expect(app.fileHistory.fromDiffPressed()).toBe(true);
});

it("reads a working-tree file's history again once a commit made in the app moved HEAD", async () => {
	const app = await setup({ repo: DRAFTED_WITH_A_NOTE });
	await app.repo.open();
	await app.staging.open();
	await app.staging.stageFile("notes.txt");
	await app.staging.openFile("src/math-util.ts");
	await app.fileHistory.pressFromDiff();

	await app.staging.commit("add the notes");

	await expect.poll(() => app.fileHistory.fromDiffPressed()).toBe(false);
});

it("lists a working-tree file's history from its menu in the changed files", async () => {
	const app = await setup({ repo: DRAFTED });
	await app.repo.open();
	await app.staging.open();
	await app.staging.unstagedFileContextMenu("src/math-util.ts");

	app.contextMenu.choose("Show file history");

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

	app.contextMenu.choose("Show file history");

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
	app.contextMenu.choose("Show file history");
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

	app.contextMenu.choose("Show file history");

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

	app.contextMenu.choose("Show file history");

	expect(await app.fileHistory.says()).toBe(
		"Never committed. No commit holds this file yet.",
	);
});
