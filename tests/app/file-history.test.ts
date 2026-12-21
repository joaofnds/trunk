import { afterEach, expect, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";

afterEach(teardown);

const ADDED = Array.from(
	{ length: 20 },
	(_, at) => `export const value${at + 1} = ${at + 1};`,
);
const EDITED = "export const value7 = 7 + offset;";
const MOVED = ADDED.map((line) =>
	line === "export const value7 = 7;" ? EDITED : line,
);
const LAST = "export const value20 = 20 * scale;";
const NEWEST = [...MOVED.slice(0, -1), LAST];

/** A file added at one path, moved to another with one line changed, so git
 *  follows it through a rename that is also an edit, and then edited again. */
const MOVED_AND_EDITED: RepoSpec = {
	steps: [
		{ step: "file", path: "src/util.ts", content: `${ADDED.join("\n")}\n` },
		{ step: "commit", message: "add util" },
		{ step: "removeFile", path: "src/util.ts" },
		{
			step: "file",
			path: "src/math-util.ts",
			content: `${MOVED.join("\n")}\n`,
		},
		{ step: "commit", message: "rename a file and edit one line" },
		{
			step: "file",
			path: "src/math-util.ts",
			content: `${NEWEST.join("\n")}\n`,
		},
		{ step: "commit", message: "scale the last value" },
	],
};

const TESTED = [
	'import { value20 } from "./math-util";',
	"expect(value20).toBe(20 * scale);",
];

/** The same history, with the last change also writing the file's test. */
const WITH_ITS_TEST: RepoSpec = {
	steps: [
		...MOVED_AND_EDITED.steps.slice(0, -1),
		{
			step: "file",
			path: "src/math-util.test.ts",
			content: `${TESTED.join("\n")}\n`,
		},
		{ step: "commit", message: "scale the last value" },
	],
};

const RESCALED = [
	...NEWEST.slice(0, -2),
	"export const value19 = 19 * scale;",
	LAST,
];

/** The history with its test, and a later change to the file alone. */
const RESCALED_LATER: RepoSpec = {
	steps: [
		...WITH_ITS_TEST.steps,
		{
			step: "file",
			path: "src/math-util.ts",
			content: `${RESCALED.join("\n")}\n`,
		},
		{ step: "commit", message: "scale one more value" },
	],
};

const DRAFT = "export const value1 = 1 * draft;";

/** The same history, with the file edited again in the working tree. */
const DRAFTED: RepoSpec = {
	steps: [
		...MOVED_AND_EDITED.steps,
		{
			step: "file",
			path: "src/math-util.ts",
			content: `${[DRAFT, ...NEWEST.slice(1)].join("\n")}\n`,
		},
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

/** A note written in one commit and deleted in the next. */
const DROPPED_NOTE: RepoSpec = {
	steps: [
		{ step: "file", path: "notes.txt", content: "to do\n" },
		{ step: "commit", message: "write the notes" },
		{ step: "removeFile", path: "notes.txt" },
		{ step: "commit", message: "drop the notes" },
	],
};

it("lists a deleted file's history from the parent that held it, from its menu", async () => {
	const app = await setup({ repo: DROPPED_NOTE });
	await app.repo.open();
	await app.repo.selectCommit("drop the notes");
	await app.repo.commitFileContextMenu("notes.txt");

	app.contextMenu.choose("Show file history");

	expect(
		(await app.fileHistory.changes()).map((change) => change.summary),
	).toEqual(["write the notes"]);
});

it("lists a deleted file's history from the parent that held it, from its diff", async () => {
	const app = await setup({ repo: DROPPED_NOTE });
	await app.repo.open();
	await app.repo.selectCommit("drop the notes");
	await app.repo.openCommitFile("notes.txt");

	await app.fileHistory.pressFromDiff();

	expect(
		(await app.fileHistory.changes()).map((change) => change.summary),
	).toEqual(["write the notes"]);
});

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

it("shows the whole file as an older change left it", async () => {
	const app = await setup({ repo: MOVED_AND_EDITED });
	await app.repo.open();
	await app.repo.selectCommit("scale the last value");
	await app.repo.commitFileContextMenu("src/math-util.ts");
	app.contextMenu.choose("Show file history");

	await app.fileHistory.choose("rename a file and edit one line");

	expect(await app.fileHistory.version()).toEqual({
		path: "src/math-util.ts",
		lines: MOVED,
	});
});

it("shows the file before the change that wrote a line, under the path it had", async () => {
	const app = await setup({ repo: MOVED_AND_EDITED });
	await app.repo.open();
	await app.repo.selectCommit("rename a file and edit one line");
	await app.repo.openCommitFile("src/math-util.ts");

	await app.fileHistory.showBeforeChangeOf(EDITED, "src/util.ts");

	expect(await app.fileHistory.version()).toEqual({
		path: "src/util.ts",
		lines: ADDED,
	});
});

it("goes back from the file before a change to the version it was asked from", async () => {
	const app = await setup({ repo: MOVED_AND_EDITED });
	await app.repo.open();
	await app.repo.selectCommit("scale the last value");
	await app.repo.openCommitFile("src/math-util.ts");
	await app.fileHistory.showBeforeChangeOf(LAST, "src/math-util.ts");
	await app.fileHistory.showBeforeChangeOf(EDITED, "src/util.ts");

	await app.fileHistory.back("src/math-util.ts");

	expect(await app.fileHistory.version()).toEqual({
		path: "src/math-util.ts",
		lines: MOVED,
	});
});

it("opens the commit a chosen version comes from beside it", async () => {
	const app = await setup({ repo: RESCALED_LATER });
	await app.repo.open();
	await app.repo.selectCommit("scale one more value");
	await app.repo.commitFileContextMenu("src/math-util.ts");
	app.contextMenu.choose("Show file history");

	await app.fileHistory.choose("scale the last value");

	expect(await app.fileHistory.versionCommit()).toEqual({
		summary: "scale the last value",
		files: ["src/math-util.test.ts", "src/math-util.ts"],
	});
});

it("opens the detail pane the reader closed to show a chosen version's commit", async () => {
	const app = await setup({ repo: RESCALED_LATER });
	await app.repo.open();
	await app.repo.selectCommit("scale one more value");
	await app.repo.commitFileContextMenu("src/math-util.ts");
	app.contextMenu.choose("Show file history");
	await app.repo.toggleDetailPane();

	await app.fileHistory.choose("scale the last value");

	expect((await app.fileHistory.versionCommit()).summary).toBe(
		"scale the last value",
	);
});

it("opens the commit a line's credit names, at the line, on the first press", async () => {
	const app = await setup({ repo: RESCALED_LATER });
	await app.repo.open();
	await app.repo.selectCommit("scale one more value");
	await app.repo.openCommitFile("src/math-util.ts");

	await app.fileHistory.showLastChangeOf(LAST, "src/math-util.ts");

	expect(await app.fileHistory.version()).toEqual({
		path: "src/math-util.ts",
		lines: NEWEST,
	});
	expect((await app.fileHistory.versionCommit()).summary).toBe(
		"scale the last value",
	);
});

it("lists the history of another file the version's commit changed from its menu there", async () => {
	const app = await setup({ repo: RESCALED_LATER });
	await app.repo.open();
	await app.repo.selectCommit("scale one more value");
	await app.repo.commitFileContextMenu("src/math-util.ts");
	app.contextMenu.choose("Show file history");
	await app.fileHistory.choose("scale the last value");
	await app.fileHistory.changedFileMenu("src/math-util.test.ts");

	app.contextMenu.choose("Show file history");
	await app.fileHistory.listsHistoryOf("src/math-util.test.ts");

	expect(await app.fileHistory.changes()).toEqual([
		{
			summary: "scale the last value",
			event: "Added",
			path: "src/math-util.test.ts",
		},
	]);
	expect(await app.fileHistory.version()).toEqual({
		path: "src/math-util.test.ts",
		lines: TESTED,
	});
});

it("shows another file the version's commit changed", async () => {
	const app = await setup({ repo: WITH_ITS_TEST });
	await app.repo.open();
	await app.repo.selectCommit("scale the last value");
	await app.repo.commitFileContextMenu("src/math-util.ts");
	app.contextMenu.choose("Show file history");
	await app.fileHistory.choose("scale the last value");
	await app.fileHistory.version();

	await app.fileHistory.showChangedFile("src/math-util.test.ts");

	expect(await app.fileHistory.version()).toEqual({
		path: "src/math-util.test.ts",
		lines: TESTED,
	});
});

it("finds another file the version's commit changed by its name", async () => {
	const app = await setup({ repo: WITH_ITS_TEST });
	await app.repo.open();
	await app.repo.selectCommit("scale the last value");
	await app.repo.commitFileContextMenu("src/math-util.ts");
	app.contextMenu.choose("Show file history");
	await app.fileHistory.choose("scale the last value");
	await app.fileHistory.version();

	await app.fileHistory.findChangedFile("test", "src/math-util.test.ts");

	expect(await app.fileHistory.version()).toEqual({
		path: "src/math-util.test.ts",
		lines: TESTED,
	});
});

it("finds a version of the file by its subject", async () => {
	const app = await setup({ repo: MOVED_AND_EDITED });
	await app.repo.open();
	await app.repo.selectCommit("scale the last value");
	await app.repo.commitFileContextMenu("src/math-util.ts");
	app.contextMenu.choose("Show file history");
	await app.fileHistory.changes();

	await app.fileHistory.findVersion("add util");

	expect(await app.fileHistory.version()).toEqual({
		path: "src/util.ts",
		lines: ADDED,
	});
});

it("keeps the history on its file while another file of the commit shows", async () => {
	const app = await setup({ repo: WITH_ITS_TEST });
	await app.repo.open();
	await app.repo.selectCommit("scale the last value");
	await app.repo.commitFileContextMenu("src/math-util.ts");
	app.contextMenu.choose("Show file history");
	await app.fileHistory.choose("scale the last value");
	await app.fileHistory.version();

	await app.fileHistory.showChangedFile("src/math-util.test.ts");

	expect((await app.fileHistory.changes()).map(({ path }) => path)).toEqual([
		"src/math-util.ts",
		"src/math-util.ts",
		"src/util.ts",
	]);
});

it("follows another file of the version's commit into a history of its own", async () => {
	const app = await setup({ repo: WITH_ITS_TEST });
	await app.repo.open();
	await app.repo.selectCommit("scale the last value");
	await app.repo.commitFileContextMenu("src/math-util.ts");
	app.contextMenu.choose("Show file history");
	await app.fileHistory.choose("scale the last value");
	await app.fileHistory.showChangedFile("src/math-util.test.ts");

	await app.fileHistory.followFile();

	expect(await app.fileHistory.changes()).toEqual([
		{
			summary: "scale the last value",
			event: "Added",
			path: "src/math-util.test.ts",
		},
	]);
	expect(await app.fileHistory.version()).toEqual({
		path: "src/math-util.test.ts",
		lines: TESTED,
	});
});

it("returns from a followed history to the file it was followed from", async () => {
	const app = await setup({ repo: WITH_ITS_TEST });
	await app.repo.open();
	await app.repo.selectCommit("scale the last value");
	await app.repo.commitFileContextMenu("src/math-util.ts");
	app.contextMenu.choose("Show file history");
	await app.fileHistory.choose("scale the last value");
	await app.fileHistory.showChangedFile("src/math-util.test.ts");
	await app.fileHistory.followFile();

	await app.fileHistory.backToFollowedFrom("math-util.ts", "src/math-util.ts");

	expect((await app.fileHistory.changes()).map(({ path }) => path)).toEqual([
		"src/math-util.ts",
		"src/math-util.ts",
		"src/util.ts",
	]);
	expect(await app.fileHistory.version()).toEqual({
		path: "src/math-util.ts",
		lines: NEWEST,
	});
});

it("returns from a version to the diff the reader left", async () => {
	const app = await setup({ repo: MOVED_AND_EDITED });
	await app.repo.open();
	await app.repo.selectCommit("scale the last value");
	await app.repo.openCommitFile("src/math-util.ts");
	await app.repo.commitFileContextMenu("src/math-util.ts");
	app.contextMenu.choose("Show file history");
	await app.fileHistory.choose("add util");
	await app.fileHistory.version();

	await app.fileHistory.backToDiff();

	expect(app.fileHistory.shownPath()).toBe("src/math-util.ts");
	expect(app.staging.addedLines()).toEqual([LAST]);
});

it("shows the commit a version comes from in the graph, and comes back to the version", async () => {
	const app = await setup({ repo: MOVED_AND_EDITED });
	await app.repo.open();
	await app.repo.selectCommit("scale the last value");
	await app.repo.openCommitFile("src/math-util.ts");
	await app.repo.commitFileContextMenu("src/math-util.ts");
	app.contextMenu.choose("Show file history");
	await app.fileHistory.choose("add util");
	await app.fileHistory.version();

	await app.fileHistory.showCommitInGraph();

	await expect.poll(() => app.repo.selectedInShownGraph()).toBe("add util");
	expect(app.fileHistory.listed()).toBe(false);

	await app.fileHistory.backToHistory();

	expect(await app.fileHistory.version()).toEqual({
		path: "src/util.ts",
		lines: ADDED,
	});
});

it("returns from the graph to the commit's diff the reader left", async () => {
	const app = await setup({ repo: MOVED_AND_EDITED });
	await app.repo.open();
	await app.repo.selectCommit("scale the last value");
	await app.repo.openCommitFile("src/math-util.ts");
	await app.fileHistory.pressFromDiff();
	await app.fileHistory.choose("add util");
	await app.fileHistory.version();
	await app.fileHistory.showCommitInGraph();
	await app.fileHistory.backToHistory();

	await app.fileHistory.backToDiff();

	expect(app.fileHistory.shownPath()).toBe("src/math-util.ts");
	expect(app.staging.addedLines()).toEqual([LAST]);
});

it("returns from the graph to the working-tree diff the reader left", async () => {
	const app = await setup({ repo: DRAFTED });
	await app.repo.open();
	await app.staging.open();
	await app.staging.openFile("src/math-util.ts");
	await app.fileHistory.pressFromDiff();
	await app.fileHistory.choose("add util");
	await app.fileHistory.version();
	await app.fileHistory.showCommitInGraph();
	await app.fileHistory.backToHistory();

	await app.fileHistory.backToDiff();

	expect(app.fileHistory.shownPath()).toBe("src/math-util.ts");
	expect(app.staging.addedLines()).toEqual([DRAFT]);
});

it("returns from the graph to the comparison's diff the reader left", async () => {
	const app = await setup({ repo: MOVED_AND_EDITED });
	await app.repo.open();
	await app.repo.selectCompare(
		"rename a file and edit one line",
		"scale the last value",
	);
	await app.repo.openCompareFile("src/math-util.ts");
	await app.fileHistory.pressFromDiff();
	await app.fileHistory.choose("add util");
	await app.fileHistory.version();
	await app.fileHistory.showCommitInGraph();
	await app.fileHistory.backToHistory();

	await app.fileHistory.backToDiff();

	expect(app.fileHistory.shownPath()).toBe("src/math-util.ts");
	expect(app.staging.addedLines()).toEqual([LAST]);
});

it("returns from the graph to the file the reader left", async () => {
	const app = await setup({ repo: MOVED_AND_EDITED });
	await app.repo.open();
	await app.review.openPanel();
	await app.openTrackedFile("math-util");
	await app.fileHistory.pressFromDiff();
	await app.fileHistory.choose("add util");
	await app.fileHistory.version();
	await app.fileHistory.showCommitInGraph();
	await expect.poll(() => app.repo.selectedInShownGraph()).toBe("add util");
	await app.fileHistory.backToHistory();

	await app.fileHistory.backToDiff();

	expect(app.fileHistory.shownPath()).toBe("src/math-util.ts");
	expect(app.diffPane.contextLines()).toContain(LAST);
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

it("ends a draft's history with Escape on the draft's diff", async () => {
	const app = await setup({ repo: DRAFTED });
	await app.repo.open();
	await app.staging.open();
	await app.staging.openFile("src/math-util.ts");
	await app.fileHistory.pressFromDiff();

	await app.fileHistory.escape();

	expect(app.diffPane.selectedPath()).toBe("src/math-util.ts");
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

it("lists the shown file's history in place of another file's", async () => {
	const app = await setup({ repo: MOVED_AND_EDITED });
	await app.repo.open();
	await app.repo.selectCommit("scale the last value");
	await app.repo.openCommitFile("src/math-util.ts");
	await app.fileHistory.pressFromDiff();
	await app.repo.selectCommit("rename a file and edit one line");
	await app.repo.openCommitFile("src/math-util.ts");

	await app.fileHistory.pressFromDiff();

	expect(await app.fileHistory.changes()).toEqual([
		{
			summary: "rename a file and edit one line",
			event: "Renamed from src/util.ts, and edited",
			path: "src/math-util.ts",
		},
		{ summary: "add util", event: "Added", path: "src/util.ts" },
	]);
});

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
