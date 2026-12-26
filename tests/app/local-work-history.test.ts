import { afterEach, describe, expect, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { teardown } from "./harness/index.js";
import {
	NOTES,
	notesShownAgainFromAReview,
	openStashed,
	REVISED_NOTES,
} from "./histories/revised-notes.js";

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

describe("the history of a file local work keeps as a commit", () => {
	afterEach(teardown);

	it("lists a stashed file's changes from the commit the stash was taken on", async () => {
		const app = await openStashed(REVISED_NOTES, "notes.txt");

		await app.fileHistory.pressFromDiff();

		expect(await app.fileHistory.summaries()).toEqual(BELOW);
	});

	it("lists a stashed file's changes from its file list from the commit the stash was taken on", async () => {
		const app = await openStashed(REVISED_NOTES, "notes.txt");
		await app.commitDetail.openFileMenu("notes.txt");

		app.contextMenu.choose("Show file history");

		expect(await app.fileHistory.summaries()).toEqual(BELOW);
	});

	it("lists a stashed line's changes from the commit the stash was taken on", async () => {
		const app = await openStashed(REVISED_NOTES, "notes.txt");

		await app.fileHistory.historyOfLine("beta, revised");

		expect(await app.fileHistory.summaries()).toEqual(BELOW);
	});

	it("lists a file the stash moved under the name it had where the stash was taken", async () => {
		const app = await openStashed(MOVED_NOTES, "journal.txt");

		await app.fileHistory.pressFromDiff();

		expect(await app.fileHistory.summaries()).toEqual(BELOW);
	});

	it("says no commit holds a file the stash added", async () => {
		const app = await openStashed(REVISED_NOTES, "draft.txt");

		await app.fileHistory.pressFromDiff();

		expect(await app.fileHistory.says()).toBe(
			"Never committed. No commit holds this file yet.",
		);
	});

	it("lists the changes of a file a review kept uncommitted from the commit below it", async () => {
		const app = await notesShownAgainFromAReview();

		await app.fileHistory.pressFromDiff();

		expect(await app.fileHistory.summaries()).toEqual(BELOW);
	});
});
