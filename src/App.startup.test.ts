import { fireEvent, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { StartupHarness } from "./__tests__/helpers/app/startup-harness.js";
import { repliesShown } from "./__tests__/helpers/replies-shown.js";
import App from "./App.svelte";

describe(App, () => {
	describe("startup", () => {
		let app: StartupHarness;

		beforeEach(() => {
			app = StartupHarness.withThreeTabs();
		});

		it("shows the saved tabs while the active repository opens", async () => {
			const opening = app.host.holdNextReply("open_repo");

			app.start();
			await opening.entered;
			await repliesShown();

			expect(app.tabNames()).toEqual(["first", "active", "last"]);
			expect(app.activeTab()).toBe("active");
		});

		it("opens the active repository before any other", async () => {
			const opening = app.host.holdNextReply("open_repo");

			app.start();
			await opening.entered;
			await repliesShown();

			expect(app.paths("open_repo")).toEqual(["/active"]);
		});

		it("reads no history before the repository is open", async () => {
			const opening = app.host.holdNextReply("open_repo");

			app.start();
			await opening.entered;
			await repliesShown();

			expect(app.paths("get_commit_graph")).toEqual([]);
		});

		it("reads the refs and the status of the active repository once", async () => {
			await app.launch();

			expect(app.paths("list_refs")).toEqual(["/active"]);
			expect(app.paths("get_status")).toEqual(["/active"]);
		});

		it("keeps a tab the user opens while the saved tabs load", async () => {
			const read = app.host.holdNextReply("prefs_open_tabs");
			app.start();
			await read.entered;

			await fireEvent.click(screen.getByRole("button", { name: "New tab" }));
			read.release(app.host.preferences.tabSession);
			await repliesShown();

			expect(app.tabNames()).toEqual(["first", "active", "last", "New Tab"]);
			expect(app.activeTab()).toBe("New Tab");
		});

		it("saves a tab the user opens while the saved tabs load beside them", async () => {
			const saved = app.host.preferences.tabSession;
			const read = app.host.holdNextReply("prefs_open_tabs");
			app.start();
			await read.entered;

			await fireEvent.click(screen.getByRole("button", { name: "New tab" }));
			read.release(saved);
			await repliesShown();

			expect(app.host.preferences.get("open_tabs")).toEqual([
				{ id: "first", repoPath: "/first", repoName: "first" },
				{ id: "active", repoPath: "/active", repoName: "active" },
				{ id: "last", repoPath: "/last", repoName: "last" },
				expect.objectContaining({ repoPath: null, repoName: "New Tab" }),
			]);
		});

		it("restores the valid tabs of a malformed list", async () => {
			app.host.preferences.set("open_tabs", [
				null,
				{ id: "active", repoPath: "/active", repoName: "active" },
				{ id: "bad" },
			]);

			await app.launch();

			expect(app.tabNames()).toEqual(["active"]);
		});

		it("restores the tabs on a retry after they could not be read", async () => {
			app.host.refusesNext("prefs_open_tabs", {
				code: "io_error",
				message: "Temporarily unavailable",
			});
			app.start();

			await fireEvent.click(
				await screen.findByRole("button", { name: "Retry opening tabs" }),
			);
			await app.historyShown();

			expect(app.tabNames()).toEqual(["first", "active", "last"]);
			expect(app.activeTab()).toBe("active");
		});

		describe("the tabs behind the active one", () => {
			it("wait for the active history to load", async () => {
				const graph = app.host.holdNextReply("get_commit_graph");
				app.start();
				await graph.entered;
				await repliesShown();

				await app.prepareNextRepository();

				expect(app.paths("open_repo")).toEqual(["/active"]);
			});

			it("open one at a time", async () => {
				await app.launch();
				const first = app.host.holdNextReply("open_repo");
				await app.prepareNextRepository();
				await first.entered;

				await app.prepareNextRepository();
				expect(app.paths("open_repo")).toEqual(["/active", "/first"]);

				first.release();
				await repliesShown();
				await app.prepareNextRepository();
				expect(app.paths("open_repo")).toEqual(["/active", "/first", "/last"]);
			});

			it("open without reading their history or status", async () => {
				await app.launch();

				await app.prepareNextRepository();
				await app.prepareNextRepository();

				expect(app.paths("open_repo")).toEqual(["/active", "/first", "/last"]);
				expect(app.paths("get_commit_graph")).toEqual(["/active"]);
				expect(app.paths("get_status")).toEqual(["/active"]);
			});

			it("open while review covers a history that is still loading", async () => {
				const graph = app.host.holdNextReply("get_commit_graph");
				app.start();
				await graph.entered;

				await app.enterReview();
				await repliesShown();
				await app.prepareNextRepository();
				await app.prepareNextRepository();

				expect(app.paths("open_repo")).toEqual(["/active", "/first", "/last"]);
			});

			it("fetch in the background without showing their history", async () => {
				app.host.preferences.set("fetch_interval_ms", 60_000);
				app.host.seedResponse("git_fetch_background", {
					outcome: "unchanged",
					remotes: [],
					graph_error: null,
					graph_rebuilds: 0,
				});
				await app.launch();
				await app.prepareNextRepository();
				await app.prepareNextRepository();

				await app.advanceFetches(3);

				expect(app.paths("git_fetch_background").toSorted()).toEqual([
					"/active",
					"/first",
					"/last",
				]);
				expect(app.paths("get_commit_graph")).toEqual(["/active"]);
			});
		});

		it("fetches nothing in the background while the active repository opens", async () => {
			app.host.preferences.set("fetch_interval_ms", 60_000);
			const opening = app.host.holdNextReply("open_repo");
			app.start();
			await opening.entered;
			await repliesShown();

			app.clock.advanceBy(120_000);

			expect(app.paths("git_fetch_background")).toEqual([]);
		});

		describe("selecting a tab", () => {
			it("shows the history of an already open repository without opening it again", async () => {
				await app.launch();
				await app.prepareNextRepository();

				await app.activate("first");
				await waitFor(() =>
					expect(screen.getAllByText("restored history")).toHaveLength(2),
				);

				expect(app.paths("open_repo")).toEqual(["/active", "/first"]);
			});

			it("keeps the commit selected in the tab it leaves", async () => {
				await app.launch();
				const selected = await app.selectedHistoryRow();

				await app.activate("last");
				await waitFor(() =>
					expect(app.paths("get_commit_graph")).toEqual(["/active", "/last"]),
				);
				await app.activate("active");
				await repliesShown();

				expect(selected).toBeInTheDocument();
				expect(selected).toHaveAttribute("aria-selected", "true");
				expect(app.paths("get_commit_graph")).toEqual(["/active", "/last"]);
			});

			it("opens only the latest of several selections made during an open", async () => {
				const opening = app.host.holdNextReply("open_repo");
				app.start();
				await opening.entered;

				await app.activate("first");
				await app.activate("last");
				opening.release();
				await app.historyShown();

				expect(app.paths("open_repo")).toEqual(["/active", "/last"]);
				expect(app.paths("get_commit_graph")).toEqual(["/last"]);
			});

			it("opens its repository while another tab's changes are still being looked for", async () => {
				await app.launch();
				const dirty = app.host.holdNextReply("is_worktree_dirty");
				await app.prepareNextRepository();
				await dirty.entered;

				await app.activate("last");
				await repliesShown();

				expect(app.paths("open_repo")).toEqual(["/active", "/first", "/last"]);
			});

			it("loads the draft saved for its commit message", async () => {
				app.host.preferences.set("commit_drafts", {
					"/last": { subject: "saved subject", body: "saved body" },
				});
				await app.launch();

				await app.activate("last");

				expect(
					await screen.findByDisplayValue("saved subject"),
				).toBeInTheDocument();
				expect(screen.getByDisplayValue("saved body")).toBeInTheDocument();
			});

			it("forgets the saved draft once the user empties it", async () => {
				app.host.preferences.set("commit_drafts", {
					"/last": { subject: "saved subject", body: "saved body" },
				});
				await app.launch();
				await app.activate("last");
				await screen.findByDisplayValue("saved subject");

				await app.clearDraft("saved subject", "saved body");

				expect(app.host.preferences.get("commit_drafts")).toEqual({});
			});
		});
	});
});
