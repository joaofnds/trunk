import { fireEvent, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { CLEAN } from "./__tests__/helpers/app/clean-status.js";
import {
	DISK_FULL,
	UpdatingApp,
	updateIn,
} from "./__tests__/helpers/app/updating-app.js";
import { insideInert } from "./__tests__/helpers/inert.js";
import { press } from "./__tests__/helpers/press-button.js";
import { repliesShown } from "./__tests__/helpers/replies-shown.js";
import App from "./App.svelte";

let app: UpdatingApp;
beforeEach(() => {
	app = UpdatingApp.withTwoRepositories();
	app.hasDownloaded("first-permit");
});

describe(App, () => {
	describe("update restart", () => {
		it("installs the confirmed version under the backend's permit", async () => {
			await app.launch();

			await app.confirmRestart();
			await app.untilRestartBegins();
			await repliesShown();

			expect(app.host.sent("updates_prepare")).toEqual([{ version: "2.0.0" }]);
			expect(app.host.sent("updates_install")).toEqual([
				{ version: "2.0.0", token: "first-permit" },
			]);
			expect(screen.queryByRole("alert")).toBeNull();
		});

		it("asks before it restarts", async () => {
			await app.launch();

			await press("Restart to update to 2.0.0");

			expect(
				screen.getByRole("heading", { name: "Restart and install 2.0.0?" }),
			).toBeVisible();
			expect(app.host.count("updates_prepare")).toBe(0);
		});

		it("prepares nothing when the user declines", async () => {
			await app.launch();
			await press("Restart to update to 2.0.0");

			await press("Cancel");

			expect(
				screen.queryByRole("heading", { name: "Restart and install 2.0.0?" }),
			).toBeNull();
			expect(app.host.count("updates_prepare")).toBe(0);
		});

		it("asks again when another version replaces the one to confirm", async () => {
			await app.launch();
			await press("Restart to update to 2.0.0");

			await app.announce(updateIn("ready", { version: "3.0.0" }));

			expect(
				screen.queryByRole("heading", { name: "Restart and install 2.0.0?" }),
			).toBeNull();
			expect(
				screen.getByRole("button", { name: "Restart to update to 3.0.0" }),
			).toBeEnabled();
		});

		describe("when a closed tab is still in the saved tabs", () => {
			const remaining = [
				{ id: "active", repoPath: "/active", repoName: "active" },
			];
			beforeEach(async () => {
				await app.launch();
				await app.closeUnsaved("other");
			});

			it("saves the tabs under the restart's permit", async () => {
				await app.confirmRestart();
				await app.untilRestartBegins();
				await repliesShown();

				expect(app.host.sent("prefs_set_tabs").at(-1)).toMatchObject({
					tabs: remaining,
					activeTabId: "active",
					__updatePermit: "first-permit",
				});
				expect(app.savedPreference("open_tabs")).toEqual(remaining);
			});

			it("installs nothing when the tabs cannot be saved", async () => {
				app.host.refusesNext("prefs_set_tabs", DISK_FULL);

				await app.confirmRestart();
				await app.untilRestartBegins();
				await repliesShown();

				expect(screen.getByRole("alert")).toHaveTextContent("Disk full");
				expect(app.host.count("updates_install")).toBe(0);
			});

			it("saves the tabs and installs under a new permit on the next try", async () => {
				app.host.refusesNext("prefs_set_tabs", DISK_FULL);
				await app.confirmRestart();
				await app.untilRestartBegins();
				await repliesShown();
				app.hasDownloaded("second-permit");

				await app.confirmRestart();
				await app.untilRestartBegins();
				await repliesShown();

				expect(app.savedPreference("open_tabs")).toEqual(remaining);
				expect(app.host.sent("prefs_set_tabs").at(-1)).toMatchObject({
					__updatePermit: "second-permit",
				});
				expect(app.host.sent("updates_install")).toEqual([
					{ version: "2.0.0", token: "second-permit" },
				]);
			});
		});

		describe("over an unfinished merge resolution", () => {
			beforeEach(async () => {
				await app.leaveUnfinishedMerge("draft.txt", "unfinished resolution");
				await app.confirmRestart();
			});

			it("refuses the restart and names the file", () => {
				expect(screen.getByRole("alert")).toHaveTextContent(
					"Save or discard edited Output for draft.txt in /active before restarting.",
				);
				expect(app.host.count("updates_prepare")).toBe(0);
				expect(app.frozen()).toBe(false);
			});

			it("keeps the resolution", async () => {
				await app.dismissPanel();

				await fireEvent.click(screen.getByText("draft.txt"));

				expect(
					await screen.findByRole("textbox", { name: "Merge output" }),
				).toHaveValue("unfinished resolution");
			});
		});

		describe("while Trunk is counting a repository's changes", () => {
			it("says what the restart waits for and takes input", async () => {
				await app.launch();

				await app.restartDuringRefresh();

				expect(
					screen.getByText(
						"Trunk will restart when the current work finishes.",
					),
				).toBeVisible();
				expect(app.frozen()).toBe(false);
				expect(app.host.count("updates_prepare")).toBe(0);
			});

			it("installs once the status is in", async () => {
				await app.launch();
				const refresh = await app.restartDuringRefresh();

				refresh.release(CLEAN);
				await app.untilRestartBegins();
				await repliesShown();

				expect(app.host.count("updates_install")).toBe(1);
			});

			it("prepares nothing when the restart is cancelled first", async () => {
				await app.launch();
				const refresh = await app.restartDuringRefresh();

				await press("Cancel Restart");
				refresh.release(CLEAN);
				await repliesShown();

				expect(
					screen.queryByText(
						"Trunk will restart when the current work finishes.",
					),
				).toBeNull();
				expect(app.host.count("updates_prepare")).toBe(0);
			});

			it("starts no automatic fetch", async () => {
				app.host.preferences.set("fetch_interval_ms", 60_000);
				app.host.seedResponse("git_fetch_background", {
					outcome: "unchanged",
					remotes: [],
					graph_error: null,
					graph_rebuilds: 0,
				});
				await app.launch();
				await app.restartDuringRefresh();
				const fetchesBefore = app.host.count("git_fetch_background");

				await app.advanceFetches(2);

				expect(app.host.count("git_fetch_background")).toBe(fetchesBefore);
			});

			it("brings a closed panel back when the restart begins", async () => {
				await app.launch();
				const refresh = await app.restartDuringRefresh();
				await app.dismissPanel();

				refresh.release(CLEAN);
				await app.untilRestartBegins();
				await repliesShown();

				expect(app.panel()).toBeVisible();
			});
		});

		it("finishes opening a repository picked before the restart", async () => {
			app.host.preferences.set("recent_repos", [
				{ path: "/picked", name: "picked" },
			]);
			await app.launch();
			const opening = app.host.holdNextReply("open_repo");
			await app.pickRecent("picked");
			await opening.entered;
			await app.confirmRestart();

			opening.release();
			await app.untilRestartBegins();
			await repliesShown();

			expect(app.activeTab()).toBe("picked");
			expect(app.savedPreference("recent_repos")).toEqual([
				expect.objectContaining({ path: "/picked" }),
			]);
			expect(app.host.count("updates_install")).toBe(1);
		});

		describe("while the backend finishes hidden work", () => {
			it("takes no input", async () => {
				const drain = app.host.holdNextReply("updates_drained");
				await app.launch();

				await app.confirmRestart();
				await app.untilRestartBegins();
				await drain.entered;

				expect(app.frozen()).toBe(true);
				expect(insideInert(app.panel())).toBe(false);
			});

			it.each([
				{
					way: "its shortcut",
					ask: () => fireEvent.keyDown(window, { key: ",", metaKey: true }),
				},
				{ way: "the menu", ask: () => app.host.emit("settings-open", null) },
			])("opens no Settings over the panel from $way", async ({ ask }) => {
				const drain = app.host.holdNextReply("updates_drained");
				await app.launch();
				await app.confirmRestart();
				await app.untilRestartBegins();
				await drain.entered;

				await ask();
				await repliesShown();

				expect(screen.queryByRole("dialog", { name: "Settings" })).toBeNull();
			});

			it("calls the restart off when it is cancelled", async () => {
				await app.launch();

				await app.callRestartOff();

				expect(app.host.count("updates_abort")).toBe(1);
				expect(app.host.count("updates_install")).toBe(0);
				expect(app.frozen()).toBe(false);
				expect(screen.queryByRole("alert")).toBeNull();
				expect(
					screen.getByRole("button", { name: "Restart to update to 2.0.0" }),
				).toBeEnabled();
			});

			it("asks for a refresh when a restart called off leaves the repositories unread", async () => {
				app.host.refuses("updates_resume", {
					code: "io_error",
					message: "unreadable",
				});
				await app.launch();

				await app.callRestartOff();

				expect(within(app.panel()).getByRole("alert")).toHaveTextContent(
					"Could not refresh repositories after preparing the update, so refresh before continuing: unreadable",
				);
			});
		});
	});
});
