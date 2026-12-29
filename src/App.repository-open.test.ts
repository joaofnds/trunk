import { fireEvent, screen, within } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { launchWithRecents } from "./__tests__/helpers/app/launched-with-recents.js";
import {
	dismissRecentPicker,
	openRecentPicker,
	recentPicker,
} from "./__tests__/helpers/app/repository-picker.js";
import { StartupHarness } from "./__tests__/helpers/app/startup-harness.js";
import { repliesShown } from "./__tests__/helpers/replies-shown.js";
import { itemOf } from "./__tests__/helpers/tab-strip-parts.js";
import App from "./App.svelte";
import type { CommandError } from "./lib/command-replies.js";
import { toasts } from "./lib/toast.svelte.js";

const activeTab = { id: "active", repoPath: "/active", repoName: "active" };
const otherTab = { id: "other", repoPath: "/other", repoName: "other" };
const slow = { path: "/slow", name: "slow" };
const fast = { path: "/fast", name: "fast" };
const remote = { path: "tailnet://delta/home/me/far", name: "far on delta" };
const other = { path: otherTab.repoPath, name: otherTab.repoName };
const openError: CommandError = {
	code: "not_a_git_repo",
	message: "missing repository",
};

let app: StartupHarness;

describe(App, () => {
	describe("repository opening at the initiating gesture", () => {
		it("keeps a replacement in the same tab when its restored repository fails first", async () => {
			app = new StartupHarness([activeTab, otherTab], activeTab.id);
			app.host.preferences.set("recent_repos", [fast]);
			const restored = app.host.holdNextReply("open_repo");
			const replacement = app.host.holdNextReply("open_repo");
			app.start();
			await restored.entered;

			await app.pickRecent(fast.name);
			expect(await replacement.entered).toEqual({ path: fast.path });
			restored.reject(openError);
			await repliesShown();
			replacement.release();
			await repliesShown();

			expect(
				screen.queryByRole("tab", { name: fast.name, selected: true }),
			).toBeInTheDocument();
			expect(app.host.preferences.get("open_tabs")).toContainEqual({
				id: activeTab.id,
				repoPath: fast.path,
				repoName: fast.name,
			});
			expect(toasts.items).toEqual([]);
		});

		it("keeps its current tab and Recent order when a selected restoring repository fails", async () => {
			app = await launchWithRecents([activeTab, otherTab], [slow, fast]);
			app.host.preferences.set("recent_repos", [fast, other]);
			const restored = app.host.holdNextReply("open_repo");
			await app.prepareNextRepository();
			await restored.entered;

			await app.pickRecent(other.name);
			await repliesShown();
			const beforeReply = screen.queryByRole("tab", {
				name: activeTab.repoName,
				selected: true,
			});
			restored.reject(openError);
			await repliesShown();

			expect(beforeReply).toBeInTheDocument();
			expect(app.host.preferences.get("recent_repos")).toEqual([fast, other]);
			expect(app.paths("open_repo")).toEqual([activeTab.repoPath, other.path]);
		});

		it("falls back when both the restored repository and its replacement fail", async () => {
			app = new StartupHarness([activeTab, otherTab], activeTab.id);
			app.host.preferences.set("recent_repos", [slow, fast]);
			const restored = app.host.holdNextReply("open_repo");
			const replacement = app.host.holdNextReply("open_repo");
			app.start();
			await restored.entered;

			await app.pickRecent(fast.name);
			await replacement.entered;
			restored.reject(openError);
			await repliesShown();
			replacement.reject(openError);
			await repliesShown();

			expect(
				screen.queryByRole("tab", { name: other.name, selected: true }),
			).toBeInTheDocument();
			expect(
				screen.queryByRole("tab", { name: activeTab.repoName }),
			).toBeNull();
			expect(app.host.preferences.get("recent_repos")).toEqual([slow, fast]);
		});

		it("accepts a newer Welcome choice while the first repository is opening", async () => {
			app = await launchWithRecents([activeTab], [slow, fast]);
			await fireEvent.click(screen.getByRole("button", { name: "New tab" }));
			const welcome = await screen.findByRole("list");
			const first = app.host.holdNextReply("open_repo");

			await fireEvent.click(await within(welcome).findByText(slow.name));
			await first.entered;
			await fireEvent.click(await within(welcome).findByText(fast.name));
			await repliesShown();
			first.release();
			await repliesShown();

			expect(
				screen.queryByRole("tab", { name: fast.name, selected: true }),
			).toBeInTheDocument();
			expect(app.paths("close_repo")).toEqual([slow.path]);
		});

		it("says the Welcome screen is opening a repository only once its folder is chosen", async () => {
			app = await launchWithRecents([activeTab], []);
			await fireEvent.click(screen.getByRole("button", { name: "New tab" }));
			const chooser = app.host.dialog.holdNextChoice();
			const lookup = app.host.holdNextReply("enclosing_repository");

			await fireEvent.click(
				await screen.findByRole("button", { name: "Open Repository" }),
			);
			await chooser.entered;
			const whileChoosing = screen.queryByText("Opening repository…");
			chooser.choose("/slow/src");
			await lookup.entered;

			expect(whileChoosing).toBeNull();
			expect(screen.queryByText("Opening repository…")).toBeInTheDocument();
		});

		it("says the picker is opening a repository only once its folder is chosen", async () => {
			app = await launchWithRecents([activeTab], []);
			const openPicker = await openRecentPicker();
			const chooser = app.host.dialog.holdNextChoice();
			const lookup = app.host.holdNextReply("enclosing_repository");

			await fireEvent.click(
				await within(openPicker).findByRole("button", {
					name: "Open Repository",
				}),
			);
			await chooser.entered;
			const whileChoosing = within(openPicker).queryByText(/^Opening/);
			chooser.choose("/slow/src");
			await lookup.entered;

			expect(whileChoosing).toBeNull();
			expect(
				within(openPicker).queryByText("Opening src…"),
			).toBeInTheDocument();
		});

		it("skips a Welcome folder confirmation superseded by a more recent choice", async () => {
			app = await launchWithRecents([activeTab], [slow, fast]);
			await fireEvent.click(screen.getByRole("button", { name: "New tab" }));
			const welcome = await screen.findByRole("list");
			app.host.dialog.chooses("/slow/src");
			app.host.dialog.confirms();
			const lookup = app.host.holdNextReply("enclosing_repository");

			await fireEvent.click(
				screen.getByRole("button", { name: "Open Repository" }),
			);
			await lookup.entered;
			await fireEvent.click(await within(welcome).findByText(fast.name));
			await repliesShown();
			lookup.release(slow.path);
			await repliesShown();

			expect(app.host.dialog.questions).toEqual([]);
			expect(
				screen.queryByRole("tab", { name: fast.name, selected: true }),
			).toBeInTheDocument();
		});

		it("keeps the newer picker folder when the older lookup finishes first", async () => {
			app = await launchWithRecents([activeTab], [slow, fast]);
			app.host.preferences.set("recent_repos", []);
			const openPicker = await openRecentPicker();
			const openFolder = await within(openPicker).findByRole("button", {
				name: "Open Repository",
			});
			const first = app.host.holdNextReply("enclosing_repository");
			const second = app.host.holdNextReply("enclosing_repository");
			app.host.dialog.confirms();

			app.host.dialog.chooses("/slow/src");
			await fireEvent.click(openFolder);
			await first.entered;
			app.host.dialog.chooses(fast.path);
			await fireEvent.click(openFolder);
			await second.entered;
			first.release(slow.path);
			await repliesShown();
			second.release(null);
			await repliesShown();

			expect(app.host.dialog.questions).toEqual([]);
			expect(
				screen.queryByRole("tab", { name: fast.name, selected: true }),
			).toBeInTheDocument();
		});

		it("skips the enclosing-repository confirmation when the picker was dismissed", async () => {
			app = await launchWithRecents([activeTab], [slow, fast]);
			app.host.preferences.set("recent_repos", []);
			const openPicker = await openRecentPicker();
			app.host.dialog.chooses("/slow/src");
			const lookup = app.host.holdNextReply("enclosing_repository");

			await fireEvent.click(
				await within(openPicker).findByRole("button", {
					name: "Open Repository",
				}),
			);
			await lookup.entered;
			await dismissRecentPicker();
			lookup.release(slow.path);
			await repliesShown();

			expect(app.host.dialog.questions).toEqual([]);
			expect(
				screen.queryByRole("tab", { name: activeTab.repoName, selected: true }),
			).toBeInTheDocument();
		});

		it("reports the current folder lookup failure in the picker and leaves it open", async () => {
			app = await launchWithRecents([activeTab], [slow, fast]);
			app.host.preferences.set("recent_repos", []);
			const openPicker = await openRecentPicker();
			app.host.dialog.chooses("/slow/src");
			const lookup = app.host.holdNextReply("enclosing_repository");

			await fireEvent.click(
				await within(openPicker).findByRole("button", {
					name: "Open Repository",
				}),
			);
			await lookup.entered;
			lookup.reject({ code: "spawn_error", message: "the lookup stopped" });
			await repliesShown();

			expect(recentPicker()).toBeInTheDocument();
			expect(toasts.items).toContainEqual(
				expect.objectContaining({
					message: "Could not open src: the lookup stopped",
					kind: "error",
				}),
			);
		});

		it("closes a repository on another machine that opens after its open was cancelled", async () => {
			app = await launchWithRecents([activeTab], [remote]);
			await fireEvent.click(screen.getByRole("button", { name: "New tab" }));
			const welcome = await screen.findByRole("list");
			const opening = app.host.holdNextReply("open_repo");
			await fireEvent.click(await within(welcome).findByText(remote.name));
			await opening.entered;

			await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
			opening.release();
			await repliesShown();

			expect(screen.queryByRole("tab", { name: remote.name })).toBeNull();
			expect(screen.queryByText("Connecting to delta…")).toBeNull();
			expect(app.paths("close_repo")).toEqual([remote.path]);
			expect(toasts.items).toEqual([]);
		});

		it("reports a current Welcome open failure and leaves its tab selected", async () => {
			app = await launchWithRecents([activeTab], [slow, fast]);
			await fireEvent.click(screen.getByRole("button", { name: "New tab" }));
			const welcome = await screen.findByRole("list");
			const opening = app.host.holdNextReply("open_repo");

			await fireEvent.click(await within(welcome).findByText(slow.name));
			await opening.entered;
			opening.reject(openError);
			await repliesShown();

			expect(
				screen.getByText(`Could not open slow: ${openError.message}`),
			).toBeVisible();
			expect(
				screen.queryByRole("tab", { name: "New Tab", selected: true }),
			).toBeInTheDocument();
		});
	});

	describe("opening a recent repository", () => {
		it("keeps the latest choice when the earlier repository opens last", async () => {
			app = await launchWithRecents([activeTab], [slow, fast]);
			const opening = app.host.holdNextReply("open_repo");

			await app.pickRecent(slow.name);
			expect(await opening.entered).toEqual({ path: slow.path });
			expect(screen.getByText(`Opening ${slow.name}…`)).toBeInTheDocument();
			await app.pickRecent(fast.name);
			await screen.findByRole("tab", { name: fast.name, selected: true });
			opening.release();
			await repliesShown();

			expect(
				screen.getByRole("tab", { name: fast.name, selected: true }),
			).toBeInTheDocument();
			expect(app.paths("get_commit_graph")).toEqual([
				activeTab.repoPath,
				fast.path,
			]);
			expect(app.paths("close_repo")).toEqual([activeTab.repoPath, slow.path]);
			expect(app.host.preferences.get("recent_repos")).toEqual([fast, slow]);
		});

		it("keeps the picker on its original repository when Ctrl+Tab is pressed", async () => {
			app = await launchWithRecents([activeTab, otherTab], [slow, fast]);
			await app.prepareNextRepository();
			const openPicker = await openRecentPicker();

			await fireEvent.keyDown(openPicker, { key: "Tab", ctrlKey: true });

			expect(recentPicker()).toBe(openPicker);
			expect(app.host.preferences.get("active_tab_id")).toBe(activeTab.id);
		});

		it("keeps a native Settings shortcut from covering the picker", async () => {
			app = await launchWithRecents([activeTab], [slow, fast]);
			const openPicker = await openRecentPicker();
			await app.host.emit("settings-open", null);
			await repliesShown();

			expect(screen.getAllByRole("dialog")).toEqual([openPicker]);
		});

		it("dismisses Settings on Cmd+W without closing the repository behind it", async () => {
			app = await launchWithRecents([activeTab], [slow, fast]);
			await fireEvent.keyDown(window, { key: ",", metaKey: true });
			const settings = screen.getByRole("dialog", { name: "Settings" });

			await fireEvent.keyDown(settings, { key: "w", metaKey: true });
			await repliesShown();

			expect(settings).not.toBeInTheDocument();
			expect(
				screen.getByRole("tab", { name: activeTab.repoName, selected: true }),
			).toHaveTextContent("active");
			expect(app.paths("close_repo")).toEqual([]);
		});

		it("reveals the current repository again when it is chosen in the picker", async () => {
			app = await launchWithRecents(
				[activeTab],
				[{ name: activeTab.repoName, path: activeTab.repoPath }],
			);
			const item = itemOf(activeTab.repoName);
			let revealed = false;
			item.scrollIntoView = () => {
				revealed = true;
			};

			await app.pickRecent(activeTab.repoName);
			await repliesShown();

			expect(revealed).toBe(true);
		});

		it("closes an unused repository when its initiating tab closes during the open", async () => {
			app = await launchWithRecents([activeTab], [slow, fast]);
			const opening = app.host.holdNextReply("open_repo");

			await app.pickRecent(slow.name);
			expect(await opening.entered).toEqual({ path: slow.path });
			await app.close(activeTab.repoName);
			opening.release();
			await repliesShown();

			expect(
				screen.getByRole("tab", { name: "New Tab", selected: true }),
			).toBeInTheDocument();
			expect(app.paths("get_commit_graph")).toEqual([activeTab.repoPath]);
			expect(app.paths("close_repo")).toEqual([activeTab.repoPath, slow.path]);
		});

		it("shares an overlapping open with another tab when the first tab closes", async () => {
			app = await launchWithRecents([activeTab, otherTab], [slow, fast]);
			await app.prepareNextRepository();
			const opening = app.host.holdNextReply("open_repo");

			await app.pickRecent(slow.name);
			expect(await opening.entered).toEqual({ path: slow.path });
			await app.close(activeTab.repoName);
			await app.pickRecent(slow.name);
			opening.release();
			await repliesShown();

			expect(
				screen.getByRole("tab", { name: slow.name, selected: true }),
			).toBeInTheDocument();
			expect(app.paths("open_repo")).toEqual([
				activeTab.repoPath,
				otherTab.repoPath,
				slow.path,
			]);
			expect(app.paths("close_repo")).not.toContain(slow.path);
		});

		it("keeps the old repository when Escape cancels an open", async () => {
			app = await launchWithRecents([activeTab], [slow, fast]);
			const opening = app.host.holdNextReply("open_repo");

			await app.pickRecent(slow.name);
			expect(await opening.entered).toEqual({ path: slow.path });
			await dismissRecentPicker();
			opening.release();
			await repliesShown();

			expect(
				screen.queryByRole("tab", { name: activeTab.repoName, selected: true }),
			).toBeInTheDocument();
			expect(app.paths("close_repo")).toEqual([slow.path]);
		});

		it("remembers repositories in choice order when they open in different tabs", async () => {
			app = await launchWithRecents([activeTab], [slow, fast]);
			await fireEvent.click(screen.getByRole("button", { name: "New tab" }));
			const welcome = await screen.findByRole("list");
			const opening = app.host.holdNextReply("open_repo");

			await fireEvent.click(await within(welcome).findByText(slow.name));
			expect(await opening.entered).toEqual({ path: slow.path });
			await app.activate(activeTab.repoName);
			await app.pickRecent(fast.name);
			await screen.findByRole("tab", { name: fast.name, selected: true });
			opening.release();
			await repliesShown();

			expect(app.host.preferences.get("recent_repos")).toEqual([fast, slow]);
			expect(
				screen.queryByRole("tab", { name: slow.name, selected: false }),
			).toBeInTheDocument();
		});

		it("reports a recent-list write failure while keeping the repository open", async () => {
			app = await launchWithRecents([activeTab], [slow, fast]);
			const write = app.host.holdNextReply(
				"prefs_set",
				({ key }) => key === "recent_repos",
			);

			await app.pickRecent(fast.name);
			await write.entered;
			write.reject({ code: "io_error", message: "the disk is full" });
			await repliesShown();

			expect(
				screen.getByRole("tab", { name: fast.name, selected: true }),
			).toBeInTheDocument();
			expect(toasts.items).toContainEqual(
				expect.objectContaining({
					message:
						"Opened fast, but could not save it in Recent: the disk is full",
					kind: "error",
				}),
			);
		});

		it("keeps a reopened picker visible and silent when the superseded open fails", async () => {
			app = await launchWithRecents([activeTab], [slow, fast]);
			const opening = app.host.holdNextReply("open_repo");

			await app.pickRecent(slow.name);
			expect(await opening.entered).toEqual({ path: slow.path });
			await app.pickRecent(fast.name);
			await screen.findByRole("tab", { name: fast.name, selected: true });
			await repliesShown();
			await openRecentPicker();
			opening.reject({ code: "not_a_git_repo", message: "the drive is gone" });
			await repliesShown();

			expect(recentPicker()).toBeInTheDocument();
			expect(toasts.items).toEqual([]);
		});

		it("switches to the tab already showing a repository picked on the welcome screen", async () => {
			app = await launchWithRecents(
				[activeTab],
				[{ path: activeTab.repoPath, name: activeTab.repoName }],
			);
			await fireEvent.click(screen.getByRole("button", { name: "New tab" }));

			await fireEvent.click(
				await within(screen.getByTestId("welcome-screen")).findByText(
					activeTab.repoName,
				),
			);
			await repliesShown();

			expect(app.paths("open_repo")).toEqual([activeTab.repoPath]);
			expect(app.tabNames()).toEqual([activeTab.repoName]);
		});
	});
});
