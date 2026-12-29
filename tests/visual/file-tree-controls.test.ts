import { afterAll, beforeAll, describe, expect, test } from "vitest";
import type { RepoSpec } from "../app/harness/host-client.js";
import { CAPTURES_AT_ONCE } from "./captures.js";
import { type Control, fileTrees, PANE_WIDTH } from "./file-tree-driver.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import { FILLED_EDGE_TO_EDGE } from "./selected-row-paint.js";

const ROOT_FILE = "readme.md";
const UNCOMMITTED_FILE = "working/new.ts";
const FIRST_NESTED_FILE = "large/file-0.ts";
const LAST_NESTED_FILE = "large/zz-last.ts";
const FILE_COUNT = 100;
const FILTER_CONTROLS: Control[] = ["field", "close", "bulk", "mode"];
const STAGING_REPO: RepoSpec = {
	steps: [
		{ step: "file", path: ROOT_FILE, content: "root file" },
		{ step: "commit", message: "Add readme" },
		{ step: "file", path: UNCOMMITTED_FILE, content: "uncommitted file" },
	],
};
const COMMIT_REPO: RepoSpec = {
	steps: [
		{ step: "file", path: ROOT_FILE, content: "root file" },
		{ step: "file", path: "small/one.ts", content: "one" },
		...Array.from({ length: FILE_COUNT - 3 }, (_, index) => ({
			step: "file" as const,
			path: `large/file-${index}.ts`,
			content: "another file",
		})),
		{ step: "file", path: LAST_NESTED_FILE, content: "last nested file" },
		{ step: "commit", message: "Add a large file tree" },
	],
};

const LINES = 123_456;
const COUNTED_REPO: RepoSpec = {
	steps: [
		{ step: "file", path: ROOT_FILE, content: "root file" },
		{ step: "commit", message: "Add readme" },
		{ step: "file", path: "empty.txt", content: "" },
		{ step: "commit", message: "Add an empty file" },
		{ step: "file", path: "log.txt", content: "old\n".repeat(LINES) },
		{ step: "commit", message: "Write the log" },
		{ step: "file", path: "log.txt", content: "new\n".repeat(LINES) },
		{ step: "commit", message: "Rewrite the log" },
		{ step: "file", path: ROOT_FILE, content: "edited" },
		{ step: "commit", message: "Edit readme" },
	],
};

const suite = new SuiteHarness(process.stderr);
let harness: VisualHarness;
beforeAll(async () => {
	harness = await suite.start({ cases: [], pages: CAPTURES_AT_ONCE });
});
afterAll(() => suite.teardown());

describe.concurrent("a selected row", () => {
	test("fills the commit list edge to edge, paler while the finder has the keyboard", async (context) => {
		await harness.open(context, fileTrees(STAGING_REPO), async (files) => {
			await files.openCommit("Add readme");
			const withKeyboard = await files.commitPaint("Add readme", 17);

			await files.openCommitFinder();

			expect(withKeyboard).toEqual(FILLED_EDGE_TO_EDGE);
			expect(await files.commitPaint("Add readme", 12)).toEqual(
				FILLED_EDGE_TO_EDGE,
			);
		});
	});

	test("fills the file tree edge to edge, paler while a control has the keyboard", async (context) => {
		await harness.open(context, fileTrees(STAGING_REPO), async (files) => {
			await files.openCommit("Add readme");
			await files.focusTreeAt(ROOT_FILE);
			const withKeyboard = await files.filePaint(ROOT_FILE, 17);

			await files.focusCommitFilter();

			expect(withKeyboard).toEqual(FILLED_EDGE_TO_EDGE);
			expect(await files.filePaint(ROOT_FILE, 12)).toEqual(FILLED_EDGE_TO_EDGE);
		});
	});
});

describe.concurrent("the staging tree at the pane minimum", () => {
	test("leaves the change count and the branch within reach", async (context) => {
		await harness.open(context, fileTrees(STAGING_REPO), async (files) => {
			await files.unstagedShows(UNCOMMITTED_FILE);

			expect(await files.unstagedWidth()).toBe(PANE_WIDTH);
			expect(await files.textCanBeClicked("1 changed")).toBe(true);
			expect(await files.tooltipTargetCanBeClicked("Copy main")).toBe(true);
		});
	});

	test("offers a file's stage button at the minimum hit target", async (context) => {
		await harness.open(context, fileTrees(STAGING_REPO), async (files) => {
			await files.unstagedShows(UNCOMMITTED_FILE);

			expect(await files.stageTarget(UNCOMMITTED_FILE)).toEqual({
				width: 24,
				height: 24,
			});
		});
	});

	test("moves the keyboard through its controls in order", async (context) => {
		await harness.open(context, fileTrees(STAGING_REPO), async (files) => {
			await files.unstagedShows(UNCOMMITTED_FILE);
			await files.focus("filter");

			await files.press("Tab");
			const second = await files.hasFocus("bulk");
			await files.press("Tab");

			expect(second).toBe(true);
			expect(await files.hasFocus("mode")).toBe(true);
		});
	});

	test("keeps the keyboard on the bulk action as it closes and opens the tree", async (context) => {
		await harness.open(context, fileTrees(STAGING_REPO), async (files) => {
			await files.unstagedShows(UNCOMMITTED_FILE);
			await files.focus("bulk");

			await files.press("Enter");
			await files.waitForAllClosed();
			const closed = {
				focused: await files.hasFocus("bulk"),
				files: await files.unstagedCount(UNCOMMITTED_FILE),
			};
			await files.press("Enter");
			await files.unstagedShows(UNCOMMITTED_FILE);

			expect(closed).toEqual({ focused: true, files: 0 });
			expect(await files.hasFocus("bulk")).toBe(true);
		});
	});

	test("opens its directories again when it returns from the list view", async (context) => {
		await harness.open(context, fileTrees(STAGING_REPO), async (files) => {
			await files.unstagedShows(UNCOMMITTED_FILE);

			await files.click("mode");
			await files.click("mode");

			await files.unstagedShows(UNCOMMITTED_FILE);
		});
	});

	test("fits the filter field beside every control", async (context) => {
		await harness.open(context, fileTrees(STAGING_REPO), async (files) => {
			await files.unstagedShows(UNCOMMITTED_FILE);

			await files.click("filter");

			expect(await files.filterFieldWidth()).toBeGreaterThan(100);
			expect(await files.clickable(FILTER_CONTROLS)).toEqual(FILTER_CONTROLS);
		});
	});

	test("closes the filter on Escape from another control", async (context) => {
		await harness.open(context, fileTrees(STAGING_REPO), async (files) => {
			await files.unstagedShows(UNCOMMITTED_FILE);
			await files.click("filter");
			await files.filterBy("new.ts");

			await files.closeFilterFrom("bulk");

			expect(await files.clickable(["filter"])).toEqual(["filter"]);
		});
	});

	test("shows a staged file within reach", async (context) => {
		await harness.open(context, fileTrees(STAGING_REPO), async (files) => {
			await files.unstagedShows(UNCOMMITTED_FILE);

			await files.stageEverything(UNCOMMITTED_FILE);

			expect(await files.stagedCanBeClicked(UNCOMMITTED_FILE)).toBe(true);
		});
	});
});

describe.concurrent("a large commit tree", () => {
	test("keeps the bulk action in view and focused as it opens the tree", async (context) => {
		await harness.open(context, fileTrees(COMMIT_REPO), async (files) => {
			await files.openClosedCommit("Add a large file tree");
			await files.focus("bulk");

			await files.press("Enter");
			await files.waitForCommitFile(FIRST_NESTED_FILE);

			expect(await files.detailWidth()).toBe(PANE_WIDTH);
			expect(await files.clickable(["bulk"])).toEqual(["bulk"]);
			expect(await files.hasFocus("bulk")).toBe(true);
			expect(await files.mountedRows()).toBeLessThan(FILE_COUNT);
		});
	});

	test("brings the cursor into view when the keyboard enters the tree", async (context) => {
		await harness.open(context, fileTrees(COMMIT_REPO), async (files) => {
			await files.openClosedCommit("Add a large file tree");
			await files.openFile(ROOT_FILE);
			await files.focus("bulk");
			await files.press("Enter");
			await files.waitForCommitFile(FIRST_NESTED_FILE);

			await files.press("Tab", "Tab");

			expect(await files.treeHasFocus()).toBe(true);
			expect(await files.cursor()).toEqual({ path: ROOT_FILE, inView: true });
			expect(await files.mountedRows()).toBeLessThan(FILE_COUNT);
		});
	});

	test("keeps the open file's diff when the tree closes", async (context) => {
		await harness.open(context, fileTrees(COMMIT_REPO), async (files) => {
			await files.openClosedCommit("Add a large file tree");
			await files.openFile(ROOT_FILE);
			await files.click("bulk");
			await files.waitForCommitFile(FIRST_NESTED_FILE);

			await files.click("bulk");
			await files.waitForAllClosed();

			expect(await files.commitShows("small/one.ts")).toBe(false);
			expect(await files.commitShows(ROOT_FILE)).toBe(true);
			expect(await files.opensDiff(ROOT_FILE)).toBe(true);
		});
	});

	test("fits the filter field beside every control", async (context) => {
		await harness.open(context, fileTrees(COMMIT_REPO), async (files) => {
			await files.openCommit("Add a large file tree");

			await files.click("filter");

			expect(await files.filterFieldWidth()).toBeGreaterThan(100);
			expect(await files.clickable(FILTER_CONTROLS)).toEqual(FILTER_CONTROLS);
		});
	});
});

describe.concurrent("the bar over a commit's files", () => {
	test.for([PANE_WIDTH, 280])(
		"is as tall without a line total as with a long one, in a pane of %ipx",
		async (paneWidth, context) => {
			const scene = fileTrees(COUNTED_REPO, paneWidth);
			await harness.open(context, scene, async (files) => {
				await files.openCommit("Add an empty file");
				const withoutTotal = await files.treeTop();

				await files.openCommit("Rewrite the log");
				await files.waitForLineTotal(`+${LINES}`);

				expect(await files.treeTop()).toBe(withoutTotal);
			});
		},
	);
});

describe.concurrent("a commit's pane whose file list changes length", () => {
	test("stays in place as the view switches with a file open far down", async (context) => {
		await harness.open(context, fileTrees(COMMIT_REPO), async (files) => {
			await files.openCommit("Add a large file tree");
			await files.scrollDetail(100_000);
			await files.openFile(ROOT_FILE);
			await files.scrollDetail(0);
			const before = await files.tops("bulk", "mode");

			await files.switchTo("list");
			const asList = await files.tops("bulk", "mode");
			await files.switchTo("tree");

			expect(asList).toEqual(before);
			expect(await files.tops("bulk", "mode")).toEqual(before);
		});
	});

	test("stays in place as every directory closes and opens after a scroll", async (context) => {
		await harness.open(context, fileTrees(COMMIT_REPO), async (files) => {
			await files.openCommit("Add a large file tree");
			await files.scrollDetail(40);
			const before = await files.tops("bulk", "mode");

			await files.click("bulk");
			await files.waitForAllClosed();
			const closed = await files.tops("bulk", "mode");
			await files.click("bulk");
			await files.waitForCommitFile(FIRST_NESTED_FILE);

			expect(closed).toEqual(before);
			expect(await files.tops("bulk", "mode")).toEqual(before);
		});
	});

	test("gives back the room it held once the reader scrolls up", async (context) => {
		await harness.open(context, fileTrees(COMMIT_REPO), async (files) => {
			await files.openCommit("Add a large file tree");
			await files.scrollDetail(40);
			await files.click("bulk");
			await files.waitForAllClosed();
			const held = await files.detailScroll();

			await files.scrollDetail(0);

			expect(held).toEqual({ top: 40, room: 40 });
			expect(await files.detailScroll()).toEqual({ top: 0, room: 0 });
		});
	});

	test("leaves a directory that closes at its end under the pointer", async (context) => {
		await harness.open(context, fileTrees(COMMIT_REPO), async (files) => {
			await files.openCommit("Add a large file tree");
			await files.scrollDetail(100_000);
			const before = await files.directoryTop("small");

			await files.closeDirectory("small");

			expect(await files.directoryTop("small")).toBe(before);
		});
	});

	test("keeps the bar's height as the view switches with the filter open", async (context) => {
		await harness.open(context, fileTrees(COMMIT_REPO), async (files) => {
			await files.openCommit("Add a large file tree");
			await files.click("filter");
			const before = await files.tops("field", "mode");

			await files.switchTo("list");

			expect(await files.tops("field", "mode")).toEqual(before);
		});
	});
});
