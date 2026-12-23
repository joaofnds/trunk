import type { Locator, Page } from "playwright";
import { afterAll, beforeAll, expect, test } from "vitest";
import type { RepoSpec } from "../app/harness/host-client.js";
import type { AppPage } from "./app-page.js";
import { SuiteHarness, type VisualHarness } from "./harness.js";
import type { Scene } from "./scene.js";

const COMMIT = "Add a large file tree";
const ROOT_FILE = "readme.md";
const LAST_NESTED_FILE = "large/zz-last.ts";
const FILE_COUNT = 502;
const PANE_WIDTH = 200;
const STAGING_REPO: RepoSpec = {
	steps: [
		{ step: "file", path: ROOT_FILE, content: "root file" },
		{ step: "commit", message: "Add readme" },
		{ step: "file", path: "working/new.ts", content: "uncommitted file" },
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
		{ step: "commit", message: COMMIT },
	],
};

const suite = new SuiteHarness();
let harness: VisualHarness;
beforeAll(async () => {
	harness = await suite.start({ cases: [], pages: 1 });
});
afterAll(() => suite.teardown());

/** A short window on `repo` with its files as trees in the narrowest pane. */
function fileTrees(repo: RepoSpec): Scene<AppPage> {
	return async (app, signal) => {
		await app.resize(1200, 600);
		await app.openRepository(repo, signal, {
			prefs: { right_pane_width: PANE_WIDTH, tree_view_enabled: true },
		});

		return app;
	};
}

async function isHit(locator: Locator, signal: AbortSignal): Promise<boolean> {
	return locator.evaluate(
		(element) => {
			const { left, top, width, height } = element.getBoundingClientRect();
			const hit = document.elementFromPoint(left + width / 2, top + height / 2);
			return element.contains(hit);
		},
		undefined,
		{ signal },
	);
}

function fileControls(page: Page) {
	return {
		filter: page.getByRole("button", { name: "Filter files" }),
		bulk: page.getByRole("button", {
			name: /^(Expand|Collapse) all directories$/,
		}),
		mode: page.getByRole("switch", { name: "Switch to list view" }),
		expand: page.getByRole("button", { name: "Expand all directories" }),
		collapse: page.getByRole("button", { name: "Collapse all directories" }),
		input: page.getByRole("textbox", { name: "Filter files" }),
		close: page.getByRole("button", { name: "Close filter files" }),
	};
}

function isFocused(locator: Locator, signal: AbortSignal) {
	return locator.evaluate(
		(element) => element === document.activeElement,
		undefined,
		{ signal },
	);
}

function selectedRowPaint(row: Element, percentage: number) {
	const swatch = row.appendChild(document.createElement("span"));
	swatch.style.color = `color-mix(in oklch, var(--color-accent) ${percentage}%, transparent)`;
	const tint = getComputedStyle(swatch).color;
	swatch.remove();

	const style = getComputedStyle(row);
	const pane = row.closest('[role="listbox"], [role="tree"]');
	const bounds = row.getBoundingClientRect();
	const paneBounds = pane?.getBoundingClientRect();
	return {
		tint: style.backgroundColor === tint,
		outline: style.outlineStyle,
		shadow: style.boxShadow,
		border: style.borderWidth,
		clip: style.backgroundClip,
		fillsPane:
			paneBounds !== undefined &&
			bounds.width > 0 &&
			bounds.left <= paneBounds.left &&
			bounds.right >= paneBounds.right,
	};
}

test("fills selected commit and file rows edge to edge in blue", async (context) => {
	const options = { signal: context.signal };
	const paints = await harness.open(
		context,
		fileTrees(STAGING_REPO),
		async (app) => {
			const { page } = app;
			const commit = page
				.getByTestId("commit-row")
				.filter({ hasText: "Add readme" });
			const detail = page.getByTestId("commit-detail");
			const file = detail.getByRole("treeitem").filter({
				has: page.getByTitle(ROOT_FILE, { exact: true }),
			});

			await commit.click(options);
			const commitWithKeys = await commit.evaluate(
				selectedRowPaint,
				17,
				options,
			);
			await app.emit("search-toggle");
			const finder = page.getByRole("textbox", { name: "Search commits…" });
			await finder.waitFor(options);
			const commitWhileFinding = await commit.evaluate(
				selectedRowPaint,
				12,
				options,
			);
			await finder.press("Escape", options);

			await file.click(options);
			await detail.getByRole("tree").focus(options);
			await file
				.and(detail.getByRole("treeitem", { selected: true }))
				.waitFor(options);

			const fileWithKeys = await file
				.locator("..")
				.evaluate(selectedRowPaint, 17, options);
			await detail.getByRole("button", { name: "Filter files" }).focus(options);
			const fileWithoutKeys = await file
				.locator("..")
				.evaluate(selectedRowPaint, 12, options);

			return {
				commitWithKeys,
				commitWhileFinding,
				fileWithKeys,
				fileWithoutKeys,
			};
		},
	);

	const approved = {
		tint: true,
		outline: "none",
		shadow: "none",
		border: "0px",
		clip: "border-box",
		fillsPane: true,
	};
	expect(paints).toEqual({
		commitWithKeys: approved,
		commitWhileFinding: approved,
		fileWithKeys: approved,
		fileWithoutKeys: approved,
	});
});

test("fits the staging tree controls and filter at the pane minimum", async (context) => {
	const { signal } = context;
	const options = { signal };
	await harness.open(context, fileTrees(STAGING_REPO), async ({ page }) => {
		const { filter, bulk, mode, expand, collapse, input, close } =
			fileControls(page);

		const unstaged = page.getByTestId("staging-unstaged-section");
		const file = unstaged.getByTitle("working/new.ts", { exact: true });
		await file.waitFor(options);
		await collapse.waitFor(options);
		expect(
			(await page.getByTestId("staging-unstaged-section").boundingBox(options))
				?.width,
		).toBe(PANE_WIDTH);
		expect(
			await isHit(page.getByText("1 changed", { exact: true }), signal),
		).toBe(true);
		expect(
			await isHit(page.getByTitle("Copy main", { exact: true }), signal),
		).toBe(true);

		await mode.click(options);
		await page
			.getByRole("switch", { name: "Switch to tree view" })
			.click(options);
		await file.waitFor(options);
		await collapse.waitFor(options);

		await filter.focus(options);
		await page.keyboard.press("Tab");
		expect(await isFocused(collapse, signal)).toBe(true);
		await page.keyboard.press("Tab");
		expect(await isFocused(mode, signal)).toBe(true);
		await page.keyboard.press("Shift+Tab");
		await page.keyboard.press("Enter");
		await expand.waitFor(options);
		expect(await isFocused(expand, signal)).toBe(true);
		expect(await file.count()).toBe(0);
		await page.keyboard.press("Enter");
		await collapse.waitFor(options);
		expect(await isFocused(collapse, signal)).toBe(true);
		await file.waitFor(options);

		await filter.click(options);
		expect((await input.boundingBox(options))?.width).toBeGreaterThan(100);
		for (const control of [input, close, bulk, mode]) {
			expect(await isHit(control, signal)).toBe(true);
		}
		await input.fill("new.ts", options);
		await bulk.press("Escape", options);
		await filter.waitFor(options);

		await page
			.getByRole("button", { name: "Stage all changes" })
			.click(options);
		const stagedFile = page
			.getByTestId("staging-staged-section")
			.getByTitle("working/new.ts", { exact: true });
		await stagedFile.waitFor(options);
		expect(await isHit(stagedFile, signal)).toBe(true);
		await collapse.waitFor(options);
	});
});

test("keeps the bulk action visible and reveals the keyboard cursor on entering a large commit tree", async (context) => {
	const { signal } = context;
	const options = { signal };
	await harness.open(context, fileTrees(COMMIT_REPO), async ({ page }) => {
		const { filter, bulk, mode, expand, collapse, input, close } =
			fileControls(page);

		await page
			.getByTestId("commit-row")
			.filter({ hasText: COMMIT })
			.click(options);
		const detail = page.getByTestId("commit-detail");
		const tree = detail.getByRole("tree");
		await collapse.click(options);
		await detail.getByTitle(ROOT_FILE, { exact: true }).click(options);
		expect((await detail.boundingBox(options))?.width).toBe(PANE_WIDTH);
		const selectedDiff = page.locator(
			`[data-testid="diff-path"][data-path="${ROOT_FILE}"]`,
		);
		await selectedDiff.waitFor(options);
		await detail.getByRole("treeitem", { name: /^small / }).click(options);
		await expand.focus(options);
		expect(await isHit(expand, signal)).toBe(true);

		await page.keyboard.press("Enter");
		await collapse.waitFor(options);
		expect(await isHit(collapse, signal)).toBe(true);
		expect(await isFocused(collapse, signal)).toBe(true);
		await detail
			.getByTitle("large/file-0.ts", { exact: true })
			.waitFor(options);
		expect(await tree.getByRole("treeitem").count()).toBeLessThan(FILE_COUNT);

		await page.keyboard.press("Tab");
		expect(await isFocused(mode, signal)).toBe(true);
		await page.keyboard.press("Tab");
		expect(await isFocused(tree, signal)).toBe(true);
		const last = detail.getByTitle(LAST_NESTED_FILE, { exact: true });
		expect(await last.count()).toBe(1);
		const cursor = tree.getByRole("treeitem", { selected: true });
		expect(await cursor.getAttribute("data-path", options)).toBe(ROOT_FILE);
		expect(await isHit(cursor, signal)).toBe(true);
		expect(await tree.getByRole("treeitem").count()).toBeLessThan(FILE_COUNT);

		await page.keyboard.press("Shift+Tab");
		await page.keyboard.press("Shift+Tab");
		expect(await isFocused(collapse, signal)).toBe(true);
		await page.keyboard.press("Enter");
		await expand.waitFor(options);
		expect(await detail.getByTitle(ROOT_FILE, { exact: true }).count()).toBe(1);
		expect(await selectedDiff.count()).toBe(1);
		expect(
			await detail.getByTitle("small/one.ts", { exact: true }).count(),
		).toBe(0);

		await filter.click(options);
		expect((await input.boundingBox(options))?.width).toBeGreaterThan(100);
		for (const control of [input, close, bulk, mode]) {
			expect(await isHit(control, signal)).toBe(true);
		}
	});
});
