import { afterEach, expect, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";
import {
	LAST,
	MOVED_AND_EDITED,
	RESCALED_LATER,
} from "./histories/renamed-file.js";

afterEach(teardown);

/** A note written in one commit and deleted in the next. */
const DROPPED_NOTE: RepoSpec = {
	steps: [
		{ step: "file", path: "notes.txt", content: "to do\n" },
		{ step: "commit", message: "write the notes" },
		{ step: "removeFile", path: "notes.txt" },
		{ step: "commit", message: "drop the notes" },
	],
};

/** A note added after the first commit, so comparing back to that commit
 *  shows the note deleted by a target that never held it. */
const NOTE_ADDED_LATER: RepoSpec = {
	steps: [
		{ step: "file", path: "readme.txt", content: "hello\n" },
		{ step: "commit", message: "start" },
		{ step: "file", path: "notes.txt", content: "to do\n" },
		{ step: "commit", message: "write the notes" },
	],
};

it("lists the file's changes through its rename, with the path at each step", async () => {
	const app = await setup({ repo: MOVED_AND_EDITED });
	await app.repo.open();
	await app.repo.selectCommit("scale the last value");
	await app.repo.commitFileContextMenu("src/math-util.ts");

	app.contextMenu.choose("Show file history");

	expect(await app.fileHistory.changes()).toEqual([
		{ summary: "scale the last value", event: null, path: "src/math-util.ts" },
		{
			summary: "rename a file and edit one line",
			event: "Renamed from src/util.ts, and edited",
			path: "src/math-util.ts",
		},
		{ summary: "add util", event: "Added", path: "src/util.ts" },
	]);
});

it("lists a deleted file's history with its deletion, from its menu", async () => {
	const app = await setup({ repo: DROPPED_NOTE });
	await app.repo.open();
	await app.repo.selectCommit("drop the notes");
	await app.repo.commitFileContextMenu("notes.txt");

	app.contextMenu.choose("Show file history");

	expect(
		(await app.fileHistory.changes()).map((change) => change.summary),
	).toEqual(["drop the notes", "write the notes"]);
});

it("lists a deleted file's history with its deletion, from its diff", async () => {
	const app = await setup({ repo: DROPPED_NOTE });
	await app.repo.open();
	await app.repo.selectCommit("drop the notes");
	await app.repo.openCommitFile("notes.txt");

	await app.fileHistory.pressFromDiff();

	expect(
		(await app.fileHistory.changes()).map((change) => change.summary),
	).toEqual(["drop the notes", "write the notes"]);
});

it("lists the history of a file only a comparison's base holds, from its menu", async () => {
	const app = await setup({ repo: NOTE_ADDED_LATER });
	await app.repo.open();
	await app.repo.selectCompare("write the notes", "start");
	await app.repo.compareFileContextMenu("notes.txt");

	app.contextMenu.choose("Show file history");

	expect(
		(await app.fileHistory.changes()).map((change) => change.summary),
	).toEqual(["write the notes"]);
});

it("lists the history of a file only a comparison's base holds, from its diff", async () => {
	const app = await setup({ repo: NOTE_ADDED_LATER });
	await app.repo.open();
	await app.repo.selectCompare("write the notes", "start");
	await app.repo.openCompareFile("notes.txt");

	await app.fileHistory.pressFromDiff();

	expect(
		(await app.fileHistory.changes()).map((change) => change.summary),
	).toEqual(["write the notes"]);
});

it("shows a comparison file's history open in its diff once its menu opened it", async () => {
	const app = await setup({ repo: NOTE_ADDED_LATER });
	await app.repo.open();
	await app.repo.selectCompare("write the notes", "start");
	await app.repo.compareFileContextMenu("notes.txt");
	app.contextMenu.choose("Show file history");
	await app.fileHistory.changes();

	await app.repo.openCompareFile("notes.txt");

	await expect.poll(() => app.fileHistory.fromDiffPressed()).toBe(true);
});

it("lists the same history from an author's name, the file before a change and an older commit", async () => {
	const app = await setup({ repo: RESCALED_LATER });
	const listed = async () =>
		(await app.fileHistory.changes()).map(({ summary }) => summary);
	const WHOLE = [
		"scale one more value",
		"scale the last value",
		"rename a file and edit one line",
		"add util",
	];
	await app.repo.open();
	await app.repo.selectCommit("scale the last value");
	await app.repo.openCommitFile("src/math-util.ts");

	await app.fileHistory.pressFromDiff();
	const fromOlderCommit = await listed();
	const markedAtFirst = app.fileHistory.marked();
	await app.fileHistory.escape();
	await app.fileHistory.showLastChangeOf(LAST, "src/math-util.ts");
	const fromAuthor = await listed();
	const markedFromAuthor = app.fileHistory.marked();
	await app.fileHistory.backToDiff();
	await app.fileHistory.showBeforeChangeOf(LAST, "src/math-util.ts");
	const fromBefore = await listed();

	expect([fromOlderCommit, fromAuthor, fromBefore]).toEqual([
		WHOLE,
		WHOLE,
		WHOLE,
	]);
	expect(markedAtFirst).toEqual(["scale the last value"]);
	expect(markedFromAuthor).toEqual(["scale the last value"]);
	expect(app.fileHistory.marked()).toEqual(["rename a file and edit one line"]);
});

it("presses the diff's history button while the history lists its file", async () => {
	const app = await setup({ repo: MOVED_AND_EDITED });
	await app.repo.open();
	await app.repo.selectCommit("scale the last value");
	await app.repo.openCommitFile("src/math-util.ts");

	await app.fileHistory.pressFromDiff();

	expect(app.fileHistory.listed()).toBe(true);
	expect(app.fileHistory.fromDiffPressed()).toBe(true);
});

it("closes the history when the diff's history button is pressed again", async () => {
	const app = await setup({ repo: MOVED_AND_EDITED });
	await app.repo.open();
	await app.repo.selectCommit("scale the last value");
	await app.repo.openCommitFile("src/math-util.ts");
	await app.fileHistory.pressFromDiff();

	await app.fileHistory.pressFromDiff();

	expect(app.fileHistory.listed()).toBe(false);
	expect(app.fileHistory.fromDiffPressed()).toBe(false);
});

it("closes the history with the diff it was read beside", async () => {
	const app = await setup({ repo: MOVED_AND_EDITED });
	await app.repo.open();
	await app.repo.selectCommit("scale the last value");
	await app.repo.openCommitFile("src/math-util.ts");
	await app.fileHistory.pressFromDiff();

	await app.diffPane.close();

	expect(app.fileHistory.listed()).toBe(false);
});

it("lists the history in the branches' place and gives them back as they were", async () => {
	const app = await setup({ repo: MOVED_AND_EDITED });
	await app.repo.open();
	await app.branches.filter("ma");
	await app.repo.selectCommit("scale the last value");
	await app.repo.openCommitFile("src/math-util.ts");
	await app.fileHistory.pressFromDiff();
	const listed = app.branches.filterText();

	await app.fileHistory.escape();

	expect(listed).toBeNull();
	expect(app.branches.filterText()).toBe("ma");
	expect(app.diffPane.selectedPath()).toBe("src/math-util.ts");
});

it("lists the history again for another commit's diff of the file, marking that commit", async () => {
	const app = await setup({ repo: MOVED_AND_EDITED });
	await app.repo.open();
	await app.repo.selectCommit("scale the last value");
	await app.repo.openCommitFile("src/math-util.ts");
	await app.fileHistory.pressFromDiff();
	await app.repo.selectCommit("rename a file and edit one line");
	await app.repo.openCommitFile("src/math-util.ts");

	await app.fileHistory.pressFromDiff();

	expect(
		(await app.fileHistory.changes()).map(({ summary }) => summary),
	).toEqual([
		"scale the last value",
		"rename a file and edit one line",
		"add util",
	]);
	expect(app.fileHistory.marked()).toEqual(["rename a file and edit one line"]);
});
