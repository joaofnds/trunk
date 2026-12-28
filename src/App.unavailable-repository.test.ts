import { screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { StartupHarness } from "./__tests__/helpers/app/startup-harness.js";
import { repliesShown } from "./__tests__/helpers/replies-shown.js";
import App from "./App.svelte";
import type { CommandError } from "./lib/command-replies.js";
import { toasts } from "./lib/toast.svelte.js";

const MISSING: CommandError = {
	code: "not_found",
	message: "missing repository",
};

const ONLY_TAB = { id: "active", repoPath: "/active", repoName: "active" };

describe(App, () => {
	describe("a repository that will not open", () => {
		let app: StartupHarness;

		describe("behind the tab on screen", () => {
			beforeEach(async () => {
				app = StartupHarness.withThreeTabs();
				await app.launch();
			});

			it("loses its tab and leaves the one on screen", async () => {
				app.host.refusesNext("open_repo", MISSING);

				await app.prepareNextRepository();

				expect(app.tabNames()).toEqual(["active", "last"]);
				expect(app.activeTab()).toBe("active");
			});

			it("says why its tab closed", async () => {
				app.host.refusesNext("open_repo", {
					code: "not_a_git_repo",
					message: "There is no Git repository in /first",
				});

				await app.prepareNextRepository();

				expect(toasts.items).toContainEqual(
					expect.objectContaining({
						message:
							"Closed the tab for first because it could not be opened: There is no Git repository in /first",
						kind: "error",
					}),
				);
			});

			it("gives way to the adjacent tab when the user selects it", async () => {
				app.host.refusesNext("open_repo", MISSING);

				await app.activate("last");
				await repliesShown();

				expect(app.tabNames()).toEqual(["first", "active"]);
				expect(app.activeTab()).toBe("active");
			});
		});

		it("gives way to the next tab when it was on screen at the last quit", async () => {
			app = StartupHarness.withThreeTabs();
			app.host.refusesNext("open_repo", MISSING);

			await app.launch();

			expect(app.tabNames()).toEqual(["first", "last"]);
			expect(app.activeTab()).toBe("first");
			expect(app.paths("get_commit_graph")).toEqual(["/first"]);
		});

		it("gives way to the welcome screen when it was the only tab", async () => {
			app = new StartupHarness([ONLY_TAB], "active");
			app.host.refusesNext("open_repo", MISSING);

			app.start();

			expect(
				await screen.findByRole("button", { name: "Open Repository" }),
			).toBeInTheDocument();
			expect(app.tabNames()).toEqual(["New Tab"]);
			expect(app.paths("get_commit_graph")).toEqual([]);
		});

		describe("picked from the recent ones", () => {
			const unplugged = { path: "/Volumes/usb/unplugged", name: "unplugged" };

			beforeEach(async () => {
				app = new StartupHarness([ONLY_TAB], "active");
				app.host.preferences.set("recent_repos", [unplugged]);
				await app.launch();
				app.host.refusesNext("open_repo", {
					code: "not_a_git_repo",
					message: "There is no folder at /Volumes/usb/unplugged",
				});
			});

			it("says why", async () => {
				await app.pickRecent("unplugged");
				await repliesShown();

				expect(toasts.items).toContainEqual(
					expect.objectContaining({
						message:
							"Could not open unplugged: There is no folder at /Volumes/usb/unplugged",
						kind: "error",
					}),
				);
			});

			it("is let go of, so nothing waits for it", async () => {
				await app.pickRecent("unplugged");
				await repliesShown();

				expect(app.paths("close_repo")).toEqual([unplugged.path]);
			});

			it("stays in the list", async () => {
				await app.pickRecent("unplugged");
				await repliesShown();

				expect(app.host.preferences.get("recent_repos")).toEqual([unplugged]);
			});
		});
	});

	describe("a repository Trunk cannot watch", () => {
		let app: StartupHarness;

		beforeEach(async () => {
			app = StartupHarness.withThreeTabs();
			await app.launch();
		});

		it("warns that changes made outside Trunk will not show", async () => {
			await app.host.emit("watch-unavailable", { repo: "/repos/opening" });

			await waitFor(() =>
				expect(toasts.items).toContainEqual(
					expect.objectContaining({
						message:
							"Changes made outside Trunk won't show in opening until you close it and open it again.",
						kind: "error",
					}),
				),
			);
		});
	});
});
