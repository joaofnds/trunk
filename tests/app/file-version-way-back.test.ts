import { afterEach, expect, it } from "vitest";
import { setup, teardown } from "./harness/index.js";
import {
	DRAFT,
	DRAFTED,
	EDITED,
	LAST,
	MOVED_AND_EDITED,
	RESCALED,
	RESCALED_LATER,
} from "./histories/renamed-file.js";

afterEach(teardown);

it("returns with one Back to the diff an investigation of several steps started from", async () => {
	const app = await setup({ repo: RESCALED_LATER });
	await app.repo.open();
	await app.repo.selectCommit("scale one more value");
	await app.commitDetail.openFile("src/math-util.ts");
	await app.diffPane.showFullFile();
	await app.fileHistory.showLastChangeOf(LAST, "src/math-util.ts");
	await app.fileHistory.changedFileMenu("src/math-util.test.ts");
	app.contextMenu.choose("Show file history");
	await app.fileHistory.listsHistoryOf("src/math-util.test.ts");
	await app.fileHistory.showChangedFile("src/math-util.ts");
	await app.fileHistory.showBeforeChangeOf(EDITED, "src/util.ts");

	await app.fileHistory.backToDiff();

	expect(app.fileHistory.shownPath()).toBe("src/math-util.ts");
	expect(app.staging.addedLines()).toEqual([RESCALED.at(-2)]);
	expect(app.fileHistory.listed()).toBe(false);
});

it("returns from a version to the diff the reader left", async () => {
	const app = await setup({ repo: MOVED_AND_EDITED });
	await app.repo.open();
	await app.repo.selectCommit("scale the last value");
	await app.commitDetail.openFile("src/math-util.ts");
	await app.commitDetail.openFileMenu("src/math-util.ts");
	app.contextMenu.choose("Show file history");
	await app.fileHistory.choose("add util");
	await app.fileHistory.version();

	await app.fileHistory.backToDiff();

	expect(app.fileHistory.shownPath()).toBe("src/math-util.ts");
	await expect.poll(() => app.staging.addedLines()).toEqual([LAST]);
});

it("comes back from the graph to the version the reader left, with the mouse's back button", async () => {
	const app = await setup({ repo: MOVED_AND_EDITED });
	await app.repo.open();
	await app.repo.selectCommit("scale the last value");
	await app.commitDetail.openFile("src/math-util.ts");
	await app.fileHistory.pressFromDiff();
	await app.fileHistory.choose("add util");
	await app.fileHistory.version();
	await app.fileHistory.showCommitInGraph("add util");
	await expect.poll(() => app.repo.selectedInShownGraph()).toBe("add util");
	const listedOverGraph = app.fileHistory.listed();

	app.wayBack.pressMouseBack();

	expect(listedOverGraph).toBe(false);
	await expect.poll(() => app.fileHistory.marked()).toEqual(["add util"]);
	const version = await app.fileHistory.version();
	expect(version.path).toBe("src/util.ts");
});

it("comes back from the graph with a key, to the diff under the version as well", async () => {
	const app = await setup({ repo: DRAFTED });
	await app.repo.open();
	await app.staging.open();
	await app.staging.openFile("src/math-util.ts");
	await app.fileHistory.pressFromDiff();
	await app.fileHistory.choose("add util");
	await app.fileHistory.version();
	await app.fileHistory.showCommitInGraph("add util");
	await expect.poll(() => app.repo.selectedInShownGraph()).toBe("add util");

	app.wayBack.pressBackKey();
	await app.fileHistory.version();
	await app.fileHistory.backToDiff();

	expect(app.fileHistory.shownPath()).toBe("src/math-util.ts");
	expect(app.staging.addedLines()).toEqual([DRAFT]);
	expect(app.fileHistory.marked()).toEqual(["Uncommitted changes"]);
});

it("comes back from the graph to the comparison's diff the reader left", async () => {
	const app = await setup({ repo: MOVED_AND_EDITED });
	await app.repo.open();
	await app.repo.selectCompare(
		"rename a file and edit one line",
		"scale the last value",
	);
	await app.commitDetail.openFile("src/math-util.ts");
	await app.fileHistory.pressFromDiff();
	await app.fileHistory.choose("add util");
	await app.fileHistory.version();
	await app.fileHistory.showCommitInGraph("add util");

	app.wayBack.pressBackKey();
	await app.fileHistory.version();
	await app.fileHistory.backToDiff();

	expect(app.fileHistory.shownPath()).toBe("src/math-util.ts");
	expect(app.staging.addedLines()).toEqual([LAST]);
});

it("goes from a version to the diff under it with the mouse's back button", async () => {
	const app = await setup({ repo: MOVED_AND_EDITED });
	await app.repo.open();
	await app.repo.selectCommit("scale the last value");
	await app.commitDetail.openFile("src/math-util.ts");
	await app.fileHistory.pressFromDiff();
	await app.fileHistory.choose("add util");
	await app.fileHistory.version();

	app.wayBack.pressMouseBack();

	await expect
		.poll(() => app.fileHistory.marked())
		.toEqual(["scale the last value"]);
	await expect.poll(() => app.staging.addedLines()).toEqual([LAST]);
});

it("steps through the versions with Ctrl+N and Ctrl+P while the code has the focus", async () => {
	const app = await setup({ repo: DRAFTED });
	await app.repo.open();
	await app.staging.open();
	await app.staging.openFile("src/math-util.ts");
	await app.fileHistory.pressFromDiff();
	await app.fileHistory.changes();
	const seen = [app.fileHistory.marked()];
	const step = async (key: string, to: string) => {
		app.fileHistory.pressOnCode(key, { ctrlKey: true });
		await expect.poll(() => app.fileHistory.marked()).toEqual([to]);
		seen.push(app.fileHistory.marked());
	};

	await step("n", "scale the last value");
	await app.fileHistory.version();
	await step("n", "rename a file and edit one line");
	await app.fileHistory.version();
	await step("p", "scale the last value");
	await app.fileHistory.version();
	await step("p", "Uncommitted changes");

	expect(seen.flat()).toEqual([
		"Uncommitted changes",
		"scale the last value",
		"rename a file and edit one line",
		"scale the last value",
		"Uncommitted changes",
	]);
	expect(app.staging.addedLines()).toEqual([DRAFT]);
});
