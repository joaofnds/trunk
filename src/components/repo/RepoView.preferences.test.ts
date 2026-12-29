import { cleanup, fireEvent, within } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { findByTooltip } from "../../__tests__/helpers/by-tooltip.js";
import { makeCommit, makeFile } from "../../__tests__/helpers/factories.js";
import { allColumnsBut } from "../../__tests__/helpers/graph-columns.js";
import { graphOf } from "../../__tests__/helpers/graph-commits.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { PreferencesHost } from "../../__tests__/helpers/repo/preferences-host.js";
import { ShownRepository } from "../../__tests__/helpers/repo/shown-repository.js";
import { stubVirtualListLayout } from "../../__tests__/helpers/virtual-list-layout.js";
import { ViewSettings } from "../../lib/view-settings.svelte.js";
import RepoView from "./RepoView.svelte";

const SHARED_VISIBILITY = "column_visibility";
const VISIBILITY = "column_visibility:/repo";
const UNREADABLE = {
	code: "io_error",
	message: "Could not read preferences",
} as const;
const UNWRITABLE = {
	code: "io_error",
	message: "Could not write preferences",
} as const;

let host: PreferencesHost;

beforeEach(() => {
	host = PreferencesHost.untilTestEnds();
	stubVirtualListLayout({ viewportHeight: 200 });
	host.seedGraph(
		graphOf([makeCommit({ oid: "head", summary: "repository commit" })]),
	);
});

afterEach(async () => {
	cleanup();
	host.releaseHeldPreferences();
	await repliesShown();
});

describe(RepoView, () => {
	describe("columns", () => {
		it("hides a column in the repository it was hidden in alone", async () => {
			const settings = new ViewSettings();
			const first = new ShownRepository(host, settings, "/first");
			const second = new ShownRepository(host, settings, "/second");
			await repliesShown();

			await first.chooseColumn("Diff");
			await repliesShown();

			expect(first.columns()).not.toContain("diff");
			expect(second.columns()).toContain("diff");
		});

		it("keeps each repository's own once both are opened again", async () => {
			const settings = new ViewSettings();
			const first = new ShownRepository(host, settings, "/first");
			const second = new ShownRepository(host, settings, "/second");
			await repliesShown();
			await first.chooseColumn("Diff");
			await second.chooseColumn("Author");
			await repliesShown();
			cleanup();

			const firstAgain = new ShownRepository(host, settings, "/first");
			const secondAgain = new ShownRepository(host, settings, "/second");
			await repliesShown();

			expect(firstAgain.columns()).toEqual(allColumnsBut("diff"));
			expect(secondAgain.columns()).toEqual(allColumnsBut("author"));
		});

		it("shows a choice still being saved when the repository opens again", async () => {
			const settings = new ViewSettings();
			const view = new ShownRepository(host, settings);
			await repliesShown();
			const write = host.holdPreference("prefs_set", VISIBILITY);
			await view.chooseColumn("Diff");
			await write.entered;
			cleanup();

			const again = new ShownRepository(host, settings);
			await repliesShown();
			write.release();
			await repliesShown();

			expect(again.columns()).toEqual(allColumnsBut("diff"));
		});

		describe("in a repository without a choice of its own", () => {
			beforeEach(() => {
				host.preferences.set(SHARED_VISIBILITY, { diff: false });
			});

			it("starts from the choice every repository once shared", async () => {
				const view = new ShownRepository(host, new ViewSettings());
				await repliesShown();

				expect(view.columns()).toEqual(allColumnsBut("diff"));
			});

			it("adds a change to the shared choice and leaves that one as it was", async () => {
				const view = new ShownRepository(host, new ViewSettings());
				await repliesShown();

				await view.chooseColumn("Author");
				await repliesShown();

				expect(host.preferences.get(VISIBILITY)).toMatchObject({
					diff: false,
					author: false,
				});
				expect(host.preferences.get(SHARED_VISIBILITY)).toEqual({
					diff: false,
				});
			});
		});

		it("shows none until the saved choice is read", async () => {
			const read = host.holdPreference("prefs_get", VISIBILITY);
			const view = new ShownRepository(host, new ViewSettings());
			await read.entered;
			await repliesShown();
			const columnsWhileReading = view.columns();

			read.release();
			await repliesShown();

			expect(columnsWhileReading).toEqual([]);
			expect(view.columns()).toEqual(allColumnsBut());
		});

		it("shows no commit until the saved choice is read", async () => {
			const read = host.holdPreference("prefs_get", VISIBILITY);
			const view = within(
				new ShownRepository(host, new ViewSettings()).container,
			);
			await read.entered;
			await repliesShown();
			const commitWhileReading = view.queryByText("repository commit");

			read.release();
			await repliesShown();

			expect(commitWhileReading).toBeNull();
			expect(view.getByText("repository commit")).toBeVisible();
		});

		it("saves both changes when a later write recovers", async () => {
			const view = new ShownRepository(host, new ViewSettings());
			await within(view.container).findByText("repository commit");
			const write = host.holdPreference("prefs_set", VISIBILITY);

			await view.chooseColumn("Diff");
			await write.entered;
			write.reject(UNWRITABLE);
			await repliesShown();
			const savedAfterFailure = host.preferences.get(VISIBILITY);
			await view.chooseColumn("Author");
			await repliesShown();

			expect(savedAfterFailure).toBeUndefined();
			expect(host.preferences.get(VISIBILITY)).toMatchObject({
				diff: false,
				author: false,
			});
		});

		describe("when the saved choice could not be read", () => {
			let view: ShownRepository;

			beforeEach(async () => {
				host.preferences.set(VISIBILITY, { diff: false });
				const read = host.holdPreference("prefs_get", VISIBILITY);
				view = new ShownRepository(host, new ViewSettings());

				await read.entered;
				read.reject(UNREADABLE);
				await within(view.container).findByText("repository commit");
			});

			it("reads it again for a change and saves them together", async () => {
				const retry = host.holdPreference("prefs_get", VISIBILITY);

				await view.chooseColumn("Author");
				await repliesShown();
				const columnsWhileReading = view.columns();
				const savedWhileReading = host.preferences.get(VISIBILITY);
				retry.release();
				await repliesShown();

				expect(savedWhileReading).toEqual({ diff: false });
				expect(columnsWhileReading).not.toContain("author");
				expect(view.columns()).toEqual(allColumnsBut("diff", "author"));
				expect(host.preferences.get(VISIBILITY)).toMatchObject({
					diff: false,
					author: false,
				});
			});

			it("hides a column it showed when the user hides it", async () => {
				const shownBefore = view.columns();

				await view.chooseColumn("Diff");
				await repliesShown();

				expect(shownBefore).toContain("diff");
				expect(view.columns()).not.toContain("diff");
				expect(host.preferences.get(VISIBILITY)).toMatchObject({
					diff: false,
				});
			});
		});
	});

	describe("global preferences", () => {
		it("shows the chosen tree mode when returning to another mounted tab", async () => {
			const nestedFile = makeFile("src/lib/changes.ts");
			host.seedResponse("get_status", {
				unstaged: [nestedFile, makeFile("src/lib/types.ts")],
				staged: [],
				conflicted: [],
			});
			const settings = new ViewSettings();
			const first = new ShownRepository(host, settings, "/first");
			const second = new ShownRepository(host, settings, "/second");
			await second.leave();
			const firstPane = within(first.container);
			const secondPane = within(second.container);
			const listMode = { name: "Tree view", checked: false };
			const treeMode = { name: "Tree view", checked: true };
			const firstToggle = await firstPane.findByRole("switch", listMode);
			await secondPane.findByRole("switch", listMode);
			const firstChanges = await firstPane.findByTestId(
				"staging-unstaged-section",
			);
			expect(await findByTooltip(firstChanges, nestedFile.path)).toBeVisible();

			await fireEvent.click(firstToggle);
			await first.leave();
			await second.comeBack();
			const secondChanges = within(
				await secondPane.findByTestId("staging-unstaged-section"),
			);
			const tree = within(await secondChanges.findByRole("tree"));
			const directory = tree.getByRole("treeitem", { name: /src\/lib/ });

			expect(secondPane.getByRole("switch", treeMode)).toBeVisible();
			expect(directory).toHaveAttribute("aria-expanded", "true");
			expect(
				tree.getByRole("treeitem", { name: /changes\.ts/ }),
			).toHaveAttribute("aria-level", "2");
			expect(host.preferences.get("tree_view_enabled")).toBe(true);
		});
	});
});
