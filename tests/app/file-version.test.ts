import { afterEach, expect, it } from "vitest";
import { setup, teardown } from "./harness/index.js";
import {
	ADDED,
	DRAFTED,
	EDITED,
	LAST,
	MOVED,
	MOVED_AND_EDITED,
	NEWEST,
	RESCALED_LATER,
	TESTED,
	WITH_ITS_TEST,
} from "./histories/renamed-file.js";

afterEach(teardown);

it("shows the whole file as an older change left it", async () => {
	const app = await setup({ repo: MOVED_AND_EDITED });
	await app.repo.open();
	await app.repo.selectCommit("scale the last value");
	await app.commitDetail.openFileMenu("src/math-util.ts");
	app.contextMenu.choose("Show file history");
	await app.diffPane.showFullFile();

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
	await app.commitDetail.openFile("src/math-util.ts");
	await app.diffPane.showFullFile();

	await app.fileHistory.showBeforeChangeOf(EDITED, "src/util.ts");

	expect(await app.fileHistory.version()).toEqual({
		path: "src/util.ts",
		lines: ADDED,
	});
});

it("opens the commit a chosen version comes from beside it", async () => {
	const app = await setup({ repo: RESCALED_LATER });
	await app.repo.open();
	await app.repo.selectCommit("scale one more value");
	await app.commitDetail.openFileMenu("src/math-util.ts");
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
	await app.commitDetail.openFileMenu("src/math-util.ts");
	app.contextMenu.choose("Show file history");
	await app.commitDetail.toggle();

	await app.fileHistory.choose("scale the last value");

	const shown = await app.fileHistory.versionCommit();
	expect(shown.summary).toBe("scale the last value");
});

it("opens the commit a line's credit names, at the line, on the first press", async () => {
	const app = await setup({ repo: RESCALED_LATER });
	await app.repo.open();
	await app.repo.selectCommit("scale one more value");
	await app.commitDetail.openFile("src/math-util.ts");
	await app.diffPane.showFullFile();

	await app.fileHistory.showLastChangeOf(LAST, "src/math-util.ts");

	expect(await app.fileHistory.version()).toEqual({
		path: "src/math-util.ts",
		lines: NEWEST,
	});
	const shown = await app.fileHistory.versionCommit();
	expect(shown.summary).toBe("scale the last value");
});

it("lists the history of another file the version's commit changed from its menu there", async () => {
	const app = await setup({ repo: RESCALED_LATER });
	await app.repo.open();
	await app.repo.selectCommit("scale one more value");
	await app.commitDetail.openFileMenu("src/math-util.ts");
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
	await app.commitDetail.openFileMenu("src/math-util.ts");
	app.contextMenu.choose("Show file history");
	await app.diffPane.showFullFile();
	await app.fileHistory.choose("scale the last value");
	await app.fileHistory.version();

	await app.fileHistory.showChangedFile("src/math-util.test.ts");

	expect(await app.fileHistory.version()).toEqual({
		path: "src/math-util.test.ts",
		lines: TESTED,
	});
});

it("keeps the history on its file while another file of the commit shows", async () => {
	const app = await setup({ repo: WITH_ITS_TEST });
	await app.repo.open();
	await app.repo.selectCommit("scale the last value");
	await app.commitDetail.openFileMenu("src/math-util.ts");
	app.contextMenu.choose("Show file history");
	await app.fileHistory.choose("scale the last value");
	await app.fileHistory.version();

	await app.fileHistory.showChangedFile("src/math-util.test.ts");

	const changes = await app.fileHistory.changes();
	expect(changes.map(({ path }) => path)).toEqual([
		"src/math-util.ts",
		"src/math-util.ts",
		"src/util.ts",
	]);
});

it("shows a version in the diff's own content mode, and the diff in the version's", async () => {
	const app = await setup({ repo: MOVED_AND_EDITED });
	await app.repo.open();
	await app.repo.selectCommit("scale the last value");
	await app.commitDetail.openFile("src/math-util.ts");
	await app.fileHistory.pressFromDiff();
	await app.fileHistory.choose("rename a file and edit one line");
	const hunks = await app.fileHistory.version();

	await app.diffPane.showFullFile();
	const whole = await app.fileHistory.version();
	await app.fileHistory.backToDiff();

	expect(hunks.lines).toEqual(MOVED.slice(3, 10));
	expect(whole.lines).toEqual(MOVED);
	expect(app.diffPane.isInHunkMode()).toBe(false);
});

it("offers no staging on a version chosen from a draft's history", async () => {
	const app = await setup({ repo: DRAFTED });
	await app.repo.open();
	await app.staging.open();
	await app.staging.openFile("src/math-util.ts");
	await app.fileHistory.pressFromDiff();

	await app.fileHistory.choose("scale the last value");
	await app.fileHistory.version();

	expect(app.staging.stagingActions()).toEqual([]);
});

it("makes way for the file picked from File History", async () => {
	const app = await setup({ repo: WITH_ITS_TEST });
	await app.repo.open();
	await app.repo.selectCommit("scale the last value");
	await app.commitDetail.openFile("src/math-util.ts");
	await app.fileHistory.pressFromDiff();
	await app.fileHistory.choose("add util");
	await app.fileHistory.version();

	await app.events.fileHistoryChosen();
	await app.fileHistory.findFile("math-util.test");
	await app.fileHistory.listsHistoryOf("src/math-util.test.ts");

	expect(app.fileHistory.shownPath()).toBe("src/math-util.test.ts");
});
