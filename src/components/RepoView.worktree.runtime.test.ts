import { fireEvent, screen, within } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
	drainReplies,
	fileDiff,
	loadedFile,
	RepoViewHost,
} from "../__tests__/helpers/repo-view-host.js";
import { toasts } from "../lib/toast.svelte.js";

let host: RepoViewHost;

beforeEach(() => {
	host = new RepoViewHost();
	host.install();
});

afterEach(() => host.dispose());

describe("RepoView staging selection", () => {
	it.each([true, false])(
		"finishes loading another file when an older hunk action completes (changes left: %s)",
		async (fileStillChanged) => {
			const one = loadedFile("one", "first file content");
			const two = loadedFile("two", "second file content");
			host.seedResponse("get_status", {
				unstaged: [one, two],
				staged: [],
				conflicted: [],
			});
			host.seedResponse("diff_unstaged", [one]);
			await host.openRepository();
			await fireEvent.click(await screen.findByText(one.path));
			const action = host.holdNextReply("stage_hunk");
			await clickStageHunk();
			await action.entered;
			const nextDiff = host.holdNextReply("diff_unstaged");
			await fireEvent.click(screen.getByText(two.path));
			await nextDiff.entered;

			host.seedResponse("get_status", {
				unstaged: fileStillChanged ? [one, two] : [two],
				staged: [one],
				conflicted: [],
			});
			action.release({ file_still_changed: fileStillChanged });
			await drainReplies();
			nextDiff.release([two]);
			await drainReplies();

			expect(screen.getByText("second file content")).toBeVisible();
			expect(screen.queryByText("Loading diff…")).toBeNull();
			expect(
				within(screen.getByTestId("staging-staged-section")).getByText(
					one.path,
				),
			).toBeVisible();
		},
	);

	it("refreshes the newly selected staged side when a hunk leaves the unstaged side", async () => {
		const file = loadedFile("one", "unstaged content");
		const neighbor = loadedFile("neighbor", "neighbor content");
		host.seedResponse("get_status", {
			unstaged: [file],
			staged: [file, neighbor],
			conflicted: [],
		});
		host.seedResponse("diff_unstaged", [file]);
		host.seedResponse("diff_staged", [
			loadedFile("one", "original staged content"),
		]);
		await host.openRepository();
		const unstaged = within(
			await screen.findByTestId("staging-unstaged-section"),
		);
		const staged = within(screen.getByTestId("staging-staged-section"));
		await fireEvent.click(await unstaged.findByText(file.path));
		const action = host.holdNextReply("stage_hunk");
		await clickStageHunk();
		await action.entered;
		await fireEvent.click(staged.getByText(file.path));
		await screen.findByText("original staged content");

		host.seedResponse("get_status", {
			unstaged: [],
			staged: [file, neighbor],
			conflicted: [],
		});
		host.seedResponse("diff_staged", [
			loadedFile("one", "updated staged content"),
		]);
		action.release({ file_still_changed: false });
		await drainReplies();

		expect(screen.getByTestId("diff-path")).toHaveAttribute(
			"data-path",
			file.path,
		);
		expect(screen.getByText("updated staged content")).toBeVisible();
		expect(staged.getByText(file.path)).toBeVisible();
		expect(unstaged.queryByText(file.path)).toBeNull();
	});

	it("follows a reopened file to the other side when its older hunk action empties it", async () => {
		const one = loadedFile("one", "first file content");
		const two = loadedFile("two", "second file content");
		host.seedResponse("get_status", {
			unstaged: [one, two],
			staged: [],
			conflicted: [],
		});
		host.seedResponse("diff_unstaged", [one]);
		await host.openRepository();
		const unstaged = within(
			await screen.findByTestId("staging-unstaged-section"),
		);
		await fireEvent.click(await unstaged.findByText(one.path));
		const action = host.holdNextReply("stage_hunk");
		await clickStageHunk();
		await action.entered;
		host.seedResponse("diff_unstaged", [two]);
		await fireEvent.click(unstaged.getByText(two.path));
		await screen.findByText("second file content");
		host.seedResponse("diff_unstaged", [one]);
		await fireEvent.click(unstaged.getByText(one.path));
		await screen.findByText("first file content");

		host.seedResponse("get_status", {
			unstaged: [two],
			staged: [one],
			conflicted: [],
		});
		host.seedResponse("diff_unstaged", [two]);
		host.seedResponse("diff_staged", [
			loadedFile("one", "staged first file content"),
		]);
		action.release({ file_still_changed: false });
		await drainReplies();

		expect(screen.getByText("staged first file content")).toBeVisible();
		expect(screen.queryByText("second file content")).toBeNull();
	});

	it("keeps the lines selected in a different file when an older line action completes", async () => {
		const one = loadedFile("one", "first file content");
		const two = loadedFile("two", "second file content");
		host.seedResponse("get_status", {
			unstaged: [one, two],
			staged: [],
			conflicted: [],
		});
		host.seedResponse("diff_unstaged", [one]);
		await host.openRepository();
		await fireEvent.click(await screen.findByText(one.path));
		await selectChangedLine("first file content");
		const action = host.holdNextReply("stage_lines");
		await fireEvent.click(
			screen.getByRole("button", { name: "Stage Lines (1)" }),
		);
		await action.entered;
		host.seedResponse("diff_unstaged", [two]);
		await fireEvent.click(screen.getByText(two.path));
		await selectChangedLine("second file content");

		action.release({ file_still_changed: true });
		await drainReplies();

		expect(screen.getByTestId("diff-path")).toHaveAttribute(
			"data-path",
			two.path,
		);
		expect(
			screen.getByRole("button", { name: "Stage Lines (1)" }),
		).toBeEnabled();
	});

	it("keeps a pending branch navigation when an older hunk action empties its file", async () => {
		const one = loadedFile("one", "first file content");
		const two = loadedFile("two", "second file content");
		host.seedBranch();
		host.seedResponse("get_status", {
			unstaged: [one, two],
			staged: [],
			conflicted: [],
		});
		host.seedResponse("diff_unstaged", [one]);
		await host.openRepository();
		await fireEvent.click(await screen.findByText(one.path));
		const action = host.holdNextReply("stage_hunk");
		await clickStageHunk();
		await action.entered;
		const ref = host.holdNextReply("resolve_ref");
		await fireEvent.click(await screen.findByText("topic"));
		await ref.entered;

		host.seedResponse("get_status", {
			unstaged: [two],
			staged: [one],
			conflicted: [],
		});
		host.seedResponse("diff_staged", [loadedFile("one", "staged content")]);
		action.release({ file_still_changed: false });
		await screen.findByText("staged content");
		host.seedCommit("first");
		ref.release("first");

		expect(await screen.findByTestId("commit-detail")).toHaveTextContent(
			"first change",
		);
	});

	async function clickStageHunk() {
		await vi.dynamicImportSettled();
		await fireEvent.click(
			await screen.findByRole("button", { name: "Stage Hunk" }),
		);
	}

	async function selectChangedLine(content: string) {
		const line = await screen.findByText(content);
		const grip = line
			.closest(".diff-line")
			?.querySelector("[data-gutter-grip]");
		if (!grip) throw new Error("diff line has no gutter grip");

		await fireEvent.mouseDown(grip);
		await fireEvent.mouseUp(window);
	}

	it.each([
		["unstaged", "staged", "Unstage Hunk"],
		["staged", "unstaged", "Stage Hunk"],
	] as const)(
		"hides the %s hunks while the same file's %s diff loads",
		async (from, to, action) => {
			const file = {
				path: "working.txt",
				status: "Modified",
				is_binary: false,
			};
			host.seedResponse("get_status", {
				unstaged: [file],
				staged: [file],
				conflicted: [],
			});
			host.seedResponse(`diff_${from}`, [
				loadedFile("working", "previous side"),
			]);
			await host.openRepository();
			const fromSection = within(screen.getByTestId(`staging-${from}-section`));
			const toSection = within(screen.getByTestId(`staging-${to}-section`));
			await fireEvent.click(await fromSection.findByText(file.path));
			await screen.findByText("previous side");
			const pending = host.holdNextReply(`diff_${to}`);

			await fireEvent.click(toSection.getByText(file.path));
			await pending.entered;

			expect(screen.queryByText("previous side")).toBeNull();
			expect(screen.queryByRole("button", { name: action })).toBeNull();
			expect(screen.getByText("Loading diff…")).toBeVisible();

			pending.release([loadedFile("working", "selected side")]);

			expect(await screen.findByText("selected side")).toBeVisible();
			expect(screen.getByRole("button", { name: action })).toBeVisible();
		},
	);

	it("reports a diff the user opened that is rejected for want of a connection", async () => {
		const file = loadedFile("one", "first file content");
		host.seedResponse("get_status", {
			unstaged: [file],
			staged: [],
			conflicted: [],
		});
		await host.openRepository();
		const opened = host.holdNextReply("diff_unstaged");

		await fireEvent.click(await screen.findByText(file.path));
		await opened.entered;
		opened.reject({
			code: "machine_not_connected",
			message: "Not connected to delta.",
		});

		expect(await screen.findByText("Not connected to delta.")).toBeVisible();
		expect(toasts.items.map((toast) => toast.message)).toEqual([
			"Not connected to delta.",
		]);
	});

	it("drops the failure it shows while a retry of the diff is under way", async () => {
		const file = loadedFile("one", "first file content");
		host.seedResponse("get_status", {
			unstaged: [file],
			staged: [],
			conflicted: [],
		});
		await host.openRepository();
		const opened = host.holdNextReply("diff_unstaged");
		await fireEvent.click(await screen.findByText(file.path));
		await opened.entered;
		opened.reject({ code: "git_error", message: "index is locked" });
		await screen.findByText("index is locked");
		const retried = host.holdNextReply("diff_unstaged");

		await fireEvent.click(screen.getByRole("button", { name: "Retry" }));
		await retried.entered;

		expect(screen.queryByText("index is locked")).toBeNull();
	});

	describe("when a change of the repository reloads the open diff", () => {
		it("shows why a reload that was rejected failed", async () => {
			await openDiffThenReloadItRejectedAs({
				code: "git_error",
				message: "index is locked",
			});

			expect(screen.getByText("index is locked")).toBeVisible();
			expect(screen.queryByText("first file content")).toBeNull();
		});

		it.each(["machine_not_connected", "connection_ended"])(
			"keeps the diff it shows when the reload is rejected as %s",
			async (code) => {
				await openDiffThenReloadItRejectedAs({
					code,
					message: "Not connected to delta.",
				});

				expect(screen.getByText("first file content")).toBeVisible();
				expect(screen.queryByText("Not connected to delta.")).toBeNull();
			},
		);

		it("keeps the failure it shows when the reload is rejected for want of a connection", async () => {
			const file = loadedFile("one", "first file content");
			host.seedResponse("get_status", {
				unstaged: [file],
				staged: [],
				conflicted: [],
			});
			await host.openRepository();
			const opened = host.holdNextReply("diff_unstaged");
			await fireEvent.click(await screen.findByText(file.path));
			await opened.entered;
			opened.reject({ code: "git_error", message: "index is locked" });
			await screen.findByText("index is locked");
			const reload = host.holdNextReply("diff_unstaged");

			await host.emitRepoChanged({
				repo: "/repo",
				paths: [file.path],
				command_completed: true,
			});
			await reload.entered;
			reload.reject({
				code: "connection_ended",
				message: "The connection to delta ended before it answered.",
			});
			await drainReplies();

			expect(screen.getByText("index is locked")).toBeVisible();
		});

		async function openDiffThenReloadItRejectedAs(rejection: {
			code: string;
			message: string;
		}) {
			const file = loadedFile("one", "first file content");
			host.seedResponse("get_status", {
				unstaged: [file],
				staged: [],
				conflicted: [],
			});
			host.seedResponse("diff_unstaged", [file]);
			await host.openRepository();
			await fireEvent.click(await screen.findByText(file.path));
			await screen.findByText("first file content");
			const reload = host.holdNextReply("diff_unstaged");

			await host.emitRepoChanged({
				repo: "/repo",
				paths: [file.path],
				command_completed: true,
			});
			await reload.entered;
			reload.reject(rejection);
			await drainReplies();
		}
	});

	describe("when the status reload after a hunk action is rejected", () => {
		it("reports the rejection", async () => {
			await stageHunkWithStatusRejectedAs({
				code: "git_error",
				message: "index is locked",
			});

			expect(toasts.items.map((toast) => toast.message)).toEqual([
				"index is locked",
			]);
		});

		it.each(["machine_not_connected", "connection_ended"])(
			"says nothing of one rejected as %s",
			async (code) => {
				await stageHunkWithStatusRejectedAs({
					code,
					message: "Not connected to delta.",
				});

				expect(toasts.items.map((toast) => toast.message)).toEqual([]);
			},
		);

		async function stageHunkWithStatusRejectedAs(rejection: {
			code: string;
			message: string;
		}) {
			const file = loadedFile("one", "first file content");
			host.seedResponse("get_status", {
				unstaged: [file],
				staged: [],
				conflicted: [],
			});
			host.seedResponse("diff_unstaged", [file]);
			await host.openRepository();
			await fireEvent.click(await screen.findByText(file.path));
			const status = host.holdNextReply("get_status");

			await clickStageHunk();
			await status.entered;
			status.reject(rejection);
			await drainReplies();
		}
	});
});

describe("RepoView current file", () => {
	it("reports a file the user opened that is rejected for want of a connection", async () => {
		const opened = host.holdNextReply("open_current_file");

		await pickCurrentFile();
		await opened.entered;
		opened.reject({
			code: "machine_not_connected",
			message: "Not connected to delta.",
		});

		expect(await screen.findByText("Not connected to delta.")).toBeVisible();
		expect(toasts.items.map((toast) => toast.message)).toEqual([
			"Not connected to delta.",
		]);
	});

	it("drops the failure it shows while a retry of the file is under way", async () => {
		const opened = host.holdNextReply("open_current_file");
		await pickCurrentFile();
		await opened.entered;
		opened.reject({ code: "git_error", message: "index is locked" });
		await screen.findByText("index is locked");
		const retried = host.holdNextReply("open_current_file");

		await fireEvent.click(screen.getByRole("button", { name: "Retry" }));
		await retried.entered;

		expect(screen.queryByText("index is locked")).toBeNull();
	});

	describe("when a change of the repository reloads the open file", () => {
		it("shows why a reload that was rejected failed", async () => {
			await openCurrentFile();

			await reloadCurrentFileRejectedAs({
				code: "git_error",
				message: "index is locked",
			});

			expect(screen.getByText("index is locked")).toBeVisible();
			expect(screen.queryByText("current file content")).toBeNull();
		});

		it.each(["machine_not_connected", "connection_ended"])(
			"keeps the file it shows when the reload is rejected as %s",
			async (code) => {
				await openCurrentFile();

				await reloadCurrentFileRejectedAs({
					code,
					message: "Not connected to delta.",
				});

				expect(screen.getByText("current file content")).toBeVisible();
				expect(screen.queryByText("Not connected to delta.")).toBeNull();
			},
		);

		it("keeps the failure it shows when the reload is rejected for want of a connection", async () => {
			const opened = host.holdNextReply("open_current_file");
			await pickCurrentFile();
			await opened.entered;
			opened.reject({ code: "git_error", message: "index is locked" });
			await screen.findByText("index is locked");

			await reloadCurrentFileRejectedAs({
				code: "connection_ended",
				message: "The connection to delta ended before it answered.",
			});

			expect(screen.getByText("index is locked")).toBeVisible();
		});

		async function openCurrentFile() {
			host.seedResponse("open_current_file", [fileDiff("current")]);
			await pickCurrentFile();
			await screen.findByText("current file content");
		}

		async function reloadCurrentFileRejectedAs(rejection: {
			code: string;
			message: string;
		}) {
			const reload = host.holdNextReply("open_current_file");
			await host.emitRepoChanged({
				repo: "/repo",
				paths: ["current.txt"],
				command_completed: true,
			});
			await reload.entered;
			reload.reject(rejection);
			await drainReplies();
		}
	});

	async function pickCurrentFile() {
		host.seedResponse("list_tracked_files", [
			{ path: "current.txt", changed: false },
		]);
		const view = await host.openRepository();
		await view.rerender({ reviewActive: true });
		await fireEvent.click(await screen.findByText(/Comment on a file/));
		await fireEvent.click(
			await screen.findByRole("option", { name: "current.txt" }),
		);
	}
});
