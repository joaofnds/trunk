import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	REPO_A,
	REPO_B,
	RestoredApp,
} from "./__tests__/helpers/app/restored-app.js";
import { StartupHarness } from "./__tests__/helpers/app/startup-harness.js";
import { makeCommit } from "./__tests__/helpers/factories.js";
import { aPushTarget } from "./__tests__/helpers/git-names.js";
import { graphOf } from "./__tests__/helpers/graph-commits.js";
import { press } from "./__tests__/helpers/press-button.js";
import { repliesShown } from "./__tests__/helpers/replies-shown.js";
import App from "./App.svelte";

describe(App, () => {
	describe("a tab that opens another repository in place", () => {
		let app: RestoredApp;

		beforeEach(() => {
			app = RestoredApp.withOneTab();
			app.savePreferences({ recent_repos: [{ name: "B", path: REPO_B }] });
			app.host.seedResponse("get_push_target", aPushTarget("origin", "main"));
			app.host.seedGraph(
				graphOf([
					makeCommit({
						oid: "head",
						summary: "restored history",
						parent_oids: ["parent"],
						is_head: true,
						in_head_chain: true,
					}),
				]),
			);
		});

		it("loads the graph of the repository it opened", async () => {
			await app.launch();

			await app.pickRecent("B");
			await repliesShown();

			expect(app.paths("get_commit_graph")).toEqual([REPO_A, REPO_B]);
		});

		it("drops a pending redo", async () => {
			app.host.seedResponse("check_undo_available", true);
			app.host.seedResponse("head_oid", "head");
			app.host.seedResponse("undo_commit", {
				head_oid: "parent",
				undone_oid: "head",
			});
			await app.launch();
			await press("Undo");
			expect(screen.getByRole("button", { name: "Redo" })).toBeEnabled();

			await app.pickRecent("B");
			await repliesShown();

			expect(screen.getByRole("button", { name: "Redo" })).toBeDisabled();
		});

		it("can push and pull while the repository it left is still pulling", async () => {
			const pull = app.host.holdNextReply("git_pull");
			await app.launch();
			await press("Pull");
			await pull.entered;

			await app.pickRecent("B");
			await repliesShown();

			const pullButton = screen.getByRole("button", { name: "Pull" });
			expect(pullButton).toBeEnabled();
			expect(pullButton).not.toHaveAttribute("aria-busy");
			expect(screen.getByRole("button", { name: "Push" })).toBeEnabled();
		});
	});

	describe("the tab shortcuts", () => {
		it.each([
			{ keys: "Cmd+1", press: { key: "1", metaKey: true }, tab: "first" },
			{ keys: "Ctrl+Tab", press: { key: "Tab", ctrlKey: true }, tab: "last" },
			{
				keys: "Ctrl+Shift+Tab",
				press: { key: "Tab", ctrlKey: true, shiftKey: true },
				tab: "first",
			},
		])("select the $tab tab with $keys", async ({ press, tab }) => {
			const app = StartupHarness.withThreeTabs();
			await app.launch();

			await fireEvent.keyDown(window, press);

			expect(app.activeTab()).toBe(tab);
		});

		it("hand the arrow keys to the commit list of the tab they show", async () => {
			const app = StartupHarness.withThreeTabs();
			await app.launch();
			const left = app.commitList();
			left.focus();

			await fireEvent.keyDown(window, { key: "Tab", ctrlKey: true });
			await repliesShown();

			expect(app.commitList()).not.toBe(left);
			expect(app.commitList()).toHaveFocus();
		});
	});
});
