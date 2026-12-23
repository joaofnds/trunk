import { afterEach, describe, expect, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";

/** A file written, then revised. */
const NOTES: RepoSpec["steps"] = [
	{ step: "file", path: "notes.txt", content: "alpha\nbeta\ngamma\n" },
	{ step: "commit", message: "write the notes" },
	{ step: "file", path: "notes.txt", content: "alpha\nbeta, revised\ngamma\n" },
	{ step: "commit", message: "revise the notes" },
];

/** The notes with a line added above them in the working tree, and a new
 *  file beside them, for the test to keep as local work. */
const REVISED_NOTES: RepoSpec = {
	steps: [
		...NOTES,
		{
			step: "file",
			path: "notes.txt",
			content: "kept above\nalpha\nbeta, revised\ngamma\n",
		},
		{ step: "file", path: "draft.txt", content: "a draft\n" },
	],
};

/** The notes moved to a new name in the working tree, with a line added. */
const MOVED_NOTES: RepoSpec = {
	steps: [
		...NOTES,
		{ step: "removeFile", path: "notes.txt" },
		{
			step: "file",
			path: "journal.txt",
			content: "alpha\nbeta, revised\ngamma\nkept below\n",
		},
	],
};

const BELOW = ["revise the notes", "write the notes"];

type App = Awaited<ReturnType<typeof setup>>;

async function stashed(repo: RepoSpec, path: string): Promise<App> {
	const app = await setup({ repo });
	await app.repo.open();
	await app.staging.open();
	await app.staging.stageEverything();
	await app.toolbar.stash();
	await app.elapseUntil("the stash in the graph", () =>
		app.repo.commitRows().some((row) => row.includes("WIP on main"))
			? true
			: null,
	);
	await app.repo.selectStash();
	await app.repo.openCommitFile(path);
	return app;
}

async function notesShownAgainFromAReview(): Promise<App> {
	const app = await setup({ repo: REVISED_NOTES });
	await app.repo.open();
	await app.staging.open();
	await app.staging.openFile("notes.txt");
	await waitFor("the edit's diff", () => {
		const lines = app.staging.addedLines();
		return lines.length > 0 ? lines : null;
	});
	await app.composer.commentOnHunk(0);
	await app.composer.write("this line needs a look");
	await app.composer.submit();
	await app.review.openPanel();
	await app.threads.jumpToCode();
	return app;
}

async function summaries(app: App): Promise<string[]> {
	return (await app.fileHistory.changes()).map((change) => change.summary);
}

describe("the history of a file local work keeps as a commit", () => {
	afterEach(teardown);

	it("lists a stashed file's changes from the commit the stash was taken on", async () => {
		const app = await stashed(REVISED_NOTES, "notes.txt");

		await app.fileHistory.pressFromDiff();

		expect(await summaries(app)).toEqual(BELOW);
	});

	it("lists a stashed file's changes from its file list from the commit the stash was taken on", async () => {
		const app = await stashed(REVISED_NOTES, "notes.txt");
		await app.repo.commitFileContextMenu("notes.txt");

		app.contextMenu.choose("Show file history");

		expect(await summaries(app)).toEqual(BELOW);
	});

	it("lists a stashed line's changes from the commit the stash was taken on", async () => {
		const app = await stashed(REVISED_NOTES, "notes.txt");

		await app.fileHistory.historyOfLine("beta, revised");

		expect(await summaries(app)).toEqual(BELOW);
	});

	it("lists a file the stash moved under the name it had where the stash was taken", async () => {
		const app = await stashed(MOVED_NOTES, "journal.txt");

		await app.fileHistory.pressFromDiff();

		expect(await summaries(app)).toEqual(BELOW);
	});

	it("says no commit holds a file the stash added", async () => {
		const app = await stashed(REVISED_NOTES, "draft.txt");

		await app.fileHistory.pressFromDiff();

		expect(await app.fileHistory.says()).toBe(
			"Never committed. No commit holds this file yet.",
		);
	});

	it("lists the changes of a file a review kept uncommitted from the commit below it", async () => {
		const app = await notesShownAgainFromAReview();

		await app.fileHistory.pressFromDiff();

		expect(await summaries(app)).toEqual(BELOW);
	});
});
