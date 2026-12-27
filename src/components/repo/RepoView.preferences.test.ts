import { cleanup, fireEvent, within } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { findByTooltip } from "../../__tests__/helpers/by-tooltip.js";
import { makeCommit, makeFile } from "../../__tests__/helpers/factories.js";
import { graphOf } from "../../__tests__/helpers/graph-commits.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { PreferencesHost } from "../../__tests__/helpers/repo/preferences-host.js";
import { settingsMissing } from "../../__tests__/helpers/repo/settings-missing.js";
import { ShownRepository } from "../../__tests__/helpers/repo/shown-repository.js";
import { stubVirtualListLayout } from "../../__tests__/helpers/virtual-list-layout.js";
import { ViewSettings } from "../../lib/view-settings.svelte.js";
import RepoView from "./RepoView.svelte";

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
	describe("global preferences", () => {
		it("keeps both column changes when made in different mounted tabs", async () => {
			const settings = new ViewSettings();
			const first = new ShownRepository(host, settings, "/first");
			const second = new ShownRepository(host, settings, "/second");
			await second.leave();
			await repliesShown();
			const write = host.holdPreference("prefs_set", "column_visibility");

			await first.chooseColumn("Diff");
			await write.entered;
			await first.leave();
			await second.comeBack();
			await second.chooseColumn("Author");
			await repliesShown();
			const columnsWhileSaving = second.columns();
			const savedWhileWriting = host.preferences.get("column_visibility");
			write.release();
			await repliesShown();

			expect(columnsWhileSaving).toEqual([
				"ref",
				"graph",
				"message",
				"date",
				"sha",
			]);
			expect(first.columns()).toEqual(columnsWhileSaving);
			expect(savedWhileWriting).toBeUndefined();
			expect(host.preferences.get("column_visibility")).toMatchObject({
				diff: false,
				author: false,
			});
		});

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

		it("preserves saved Diff visibility across a failed read and an Author change", async () => {
			host.preferences.set("column_visibility", { diff: false });
			const settings = await settingsMissing(host, "column_visibility");
			const view = new ShownRepository(host, settings);
			await within(view.container).findByText("repository commit");
			const retry = host.holdPreference("prefs_get", "column_visibility");

			await view.chooseColumn("Author");
			await repliesShown();
			const columnsWhileReading = view.columns();
			const savedWhileReading = host.preferences.get("column_visibility");
			retry.release();
			await repliesShown();

			expect(savedWhileReading).toEqual({ diff: false });
			expect(columnsWhileReading).not.toContain("author");
			expect(view.columns()).toEqual([
				"ref",
				"graph",
				"message",
				"date",
				"sha",
			]);
			expect(host.preferences.get("column_visibility")).toMatchObject({
				diff: false,
				author: false,
			});
		});

		it("saves both column changes when a later write recovers", async () => {
			const view = new ShownRepository(host, new ViewSettings());
			await within(view.container).findByText("repository commit");
			await repliesShown();
			const write = host.holdPreference("prefs_set", "column_visibility");

			await view.chooseColumn("Diff");
			await write.entered;
			write.reject({
				code: "io_error",
				message: "Could not write preferences",
			});
			await repliesShown();
			const savedAfterFailure = host.preferences.get("column_visibility");
			await view.chooseColumn("Author");
			await repliesShown();

			expect(savedAfterFailure).toBeUndefined();
			expect(host.preferences.get("column_visibility")).toMatchObject({
				diff: false,
				author: false,
			});
		});

		it("hides a column the failed read showed when the user hides it", async () => {
			host.preferences.set("column_visibility", { diff: false });
			const settings = await settingsMissing(host, "column_visibility");
			const view = new ShownRepository(host, settings);
			await within(view.container).findByText("repository commit");
			const shownBefore = view.columns();

			await view.chooseColumn("Diff");
			await repliesShown();

			expect(shownBefore).toContain("diff");
			expect(view.columns()).not.toContain("diff");
			expect(host.preferences.get("column_visibility")).toMatchObject({
				diff: false,
			});
		});
	});
});
