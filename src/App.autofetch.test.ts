import { screen, waitFor } from "@testing-library/svelte";
import { tick } from "svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { fetchManually } from "./__tests__/helpers/app/manual-fetch.js";
import { StartupHarness } from "./__tests__/helpers/app/startup-harness.js";
import { makeCommit } from "./__tests__/helpers/factories.js";
import { aFetchReport } from "./__tests__/helpers/fetch-report.js";
import { graphOf } from "./__tests__/helpers/graph-commits.js";
import { repliesShown } from "./__tests__/helpers/replies-shown.js";
import App from "./App.svelte";
import type { FetchReport } from "./lib/command-replies.js";

const REPO = { id: "tab-1", repoPath: "/repo", repoName: "repo" };
const OTHER = { id: "tab-2", repoPath: "/other", repoName: "other" };

const fetched: FetchReport = {
	outcome: "unchanged",
	remotes: [],
	graph_error: null,
	graph_rebuilds: 0,
};
let app: StartupHarness;

beforeEach(() => {
	app = new StartupHarness([REPO], REPO.id);
	app.host.preferences.set("fetch_interval_ms", 60_000);
	app.host.seedResponse("git_fetch_background", fetched);
});

describe(App, () => {
	describe("automatic fetch coordination", () => {
		it("keeps a newer blur event when the initial focus answer arrives late", async () => {
			const releaseFocus = app.host.holdCommand("plugin:window|is_focused");
			await app.launch();
			await app.host.emit("tauri://blur", null);

			releaseFocus();
			await repliesShown();
			app.clock.advanceBy(120_000);
			await tick();
			app.clock.advanceBy(0);

			expect(app.host.count("git_fetch_background")).toBe(0);
			await app.host.emit("tauri://focus", null);
			await tick();
			app.clock.advanceBy(0);
			await waitFor(() =>
				expect(app.host.count("git_fetch_background")).toBe(1),
			);
		});

		it("releases focus listeners that finish registering after disposal", async () => {
			const releaseListeners = app.host.holdCommand("plugin:event|listen");
			app.start();
			await repliesShown();
			app.quit();

			releaseListeners();
			await repliesShown();
			const focusIds = app.host.listenerIds("tauri://focus");
			const blurIds = app.host.listenerIds("tauri://blur");
			expect(focusIds).toHaveLength(1);
			expect(blurIds).toHaveLength(1);
			const releasedIds = app.host.requests
				.filter(({ cmd }) => cmd === "plugin:event|unlisten")
				.map(({ args }) => args.eventId);
			expect(releasedIds).toEqual(
				expect.arrayContaining([...focusIds, ...blurIds]),
			);
		});

		it("keeps the current repository open when picked again", async () => {
			app.host.preferences.set("recent_repos", [
				{ path: "/repo", name: "repo" },
			]);
			await app.launch();
			const opens = app.host.count("open_repo");

			await app.pickRecent("repo");
			await waitFor(() =>
				expect(
					screen.queryByRole("dialog", { name: "Open a Recent Repository" }),
				).toBeNull(),
			);

			expect(app.host.count("close_repo")).toBe(0);
			expect(app.host.count("open_repo")).toBe(opens);
			expect(screen.getByText("restored history")).toBeInTheDocument();
		});

		it("switches to an existing repository tab without replacing or closing either repository", async () => {
			app.host.preferences.set("open_tabs", [REPO, OTHER]);
			app.host.preferences.set("recent_repos", [
				{ path: "/other", name: "other" },
			]);
			await app.launch();

			await app.pickRecent("other");
			await waitFor(() =>
				expect(app.host.preferences.get("active_tab_id")).toBe("tab-2"),
			);

			expect(app.host.count("close_repo")).toBe(0);
			expect(app.host.preferences.get("open_tabs")).toEqual([REPO, OTHER]);
		});

		it("closes a replaced repository once and fences its pending automatic outcome", async () => {
			app.host.preferences.set("recent_repos", [
				{ path: "/other", name: "other" },
			]);
			await app.launch();
			const oldCheck = app.host.holdNextReply("git_fetch_background");
			const nextCheck = app.host.holdNextReply("git_fetch_background");
			await tick();
			app.clock.advanceBy(60_000);
			expect(await oldCheck.entered).toEqual({
				path: "/repo",
				intervalMs: 60_000,
			});
			app.host.seedGraph(
				graphOf([
					makeCommit({ oid: "other-oid", summary: "other repository commit" }),
				]),
			);

			await app.pickRecent("other");
			await screen.findByText("other repository commit");
			await waitFor(() => expect(app.host.count("close_repo")).toBe(1));
			expect(
				app.host.requests
					.filter(({ cmd }) => cmd === "close_repo")
					.map(({ args }) => args),
			).toEqual([{ path: "/repo" }]);
			app.clock.advanceBy(180_000);
			expect(app.host.count("git_fetch_background")).toBe(1);
			oldCheck.release(
				aFetchReport("failed", {
					code: "remote_error",
					message: "obsolete repository failure",
				}),
			);
			await repliesShown();
			app.clock.advanceBy(0);
			expect(await nextCheck.entered).toEqual({
				path: "/other",
				intervalMs: 60_000,
			});
			expect(screen.queryByText(/obsolete repository failure/)).toBeNull();
			expect(
				app.host.requests
					.filter(({ cmd }) => cmd === "git_fetch_background")
					.map(({ args }) => args.path),
			).toEqual(["/repo", "/other"]);
			expect(app.host.count("close_repo")).toBe(1);
			nextCheck.release(fetched);
		});

		it("closes the last repository while automatic work is pending", async () => {
			await app.launch();
			const automatic = app.host.holdNextReply("git_fetch_background");
			await tick();
			app.clock.advanceBy(60_000);
			await automatic.entered;

			await app.close("repo");
			await waitFor(() => expect(app.host.count("close_repo")).toBe(1));
			expect(
				app.host.requests.find(({ cmd }) => cmd === "close_repo")?.args,
			).toEqual({
				path: "/repo",
			});
			expect(screen.queryByText("restored history")).toBeNull();
			app.clock.advanceBy(180_000);
			expect(app.host.count("git_fetch_background")).toBe(1);
			automatic.release(fetched);
		});

		it("fetches nothing in the background when the interval is 0", async () => {
			app.host.preferences.set("fetch_interval_ms", 0);
			await app.launch();

			app.clock.advanceBy(180_000);

			expect(app.host.count("git_fetch_background")).toBe(0);
		});

		it("says automatic fetch is off when the interval cannot be read", async () => {
			app.host.refusesNext(
				"prefs_get",
				{ code: "io_error", message: "unreadable" },
				({ key }) => key === "fetch_interval_ms",
			);

			await app.launch();

			expect(
				await screen.findByText(
					"Could not load how often to fetch, so automatic fetch is off: unreadable",
				),
			).toBeVisible();
		});

		it("fetches a restored tab once the interval passes and sends the queue interval", async () => {
			await app.launch();
			app.clock.advanceBy(59_999);
			expect(app.host.count("git_fetch_background")).toBe(0);
			app.clock.advanceBy(1);
			await waitFor(() =>
				expect(app.host.count("git_fetch_background")).toBe(1),
			);

			expect(
				app.host.requests.find(({ cmd }) => cmd === "git_fetch_background")
					?.args,
			).toEqual({ path: "/repo", intervalMs: 60_000 });
		});

		it("blocks automatic work during manual fetch and resets its deadline after success", async () => {
			await app.launch();
			const manual = app.host.holdNextReply("git_fetch");
			await fetchManually(app);
			await manual.entered;
			await tick();

			app.clock.advanceBy(120_000);
			expect(app.host.count("git_fetch_background")).toBe(0);
			manual.release(fetched);
			await screen.findByText("Fetched successfully");
			await tick();
			app.clock.advanceBy(59_999);
			expect(app.host.count("git_fetch_background")).toBe(0);
			app.clock.advanceBy(1);
			await waitFor(() =>
				expect(app.host.count("git_fetch_background")).toBe(1),
			);
		});

		it("does not reset an overdue automatic deadline after manual authentication fails", async () => {
			await app.launch();
			const manual = app.host.holdNextReply("git_fetch");
			await fetchManually(app);
			await manual.entered;
			await tick();
			app.clock.advanceBy(120_000);
			expect(app.host.count("git_fetch_background")).toBe(0);

			manual.reject({
				code: "auth_failure",
				message: "Authentication failed.",
			});
			await waitFor(() =>
				expect(
					screen.getByRole("button", { name: "Pull options" }),
				).toBeEnabled(),
			);
			await tick();
			app.clock.advanceBy(0);
			await waitFor(() =>
				expect(app.host.count("git_fetch_background")).toBe(1),
			);
			expect(screen.queryByText("Fetched successfully")).toBeNull();
		});
	});
});
