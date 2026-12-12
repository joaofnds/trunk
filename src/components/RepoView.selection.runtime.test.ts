import { setImmediate } from "node:timers/promises";
import {
	cleanup,
	fireEvent,
	render,
	screen,
	waitFor,
	within,
} from "@testing-library/svelte";
import { tick } from "svelte";
import {
	afterEach,
	beforeEach,
	describe,
	expect,
	it,
	onTestFinished,
	vi,
} from "vitest";
import { FakeScheduler } from "../../tests/app/fakes/scheduler.js";
import {
	installDomPolyfills,
	restoreDomPolyfills,
} from "../../tests/app/harness/dom.js";
import {
	makeCommit,
	makeMergeSides,
	makeRef,
} from "../__tests__/helpers/factories.js";
import { jumpToReviewLine } from "../__tests__/helpers/jump-to-review-line.js";
import { RepositoryReadHost } from "../__tests__/helpers/repository-read-host.js";
import { aReview } from "../__tests__/helpers/review-fixture.js";
import { aSessionCommit } from "../__tests__/helpers/session-commit-fixture.js";
import {
	aLineThread,
	aPinnedThread,
} from "../__tests__/helpers/thread-fixture.js";
import { DiffPreferences } from "../lib/diff-preferences.svelte.js";
import {
	MACHINE_CONNECTIONS,
	MachineConnections,
} from "../lib/machine-connections.svelte.js";
import { createRemoteState } from "../lib/remote-state.svelte.js";
import { SCHEDULER } from "../lib/scheduler.js";
import { getCommitDraft } from "../lib/store.js";
import { _resetToasts, toasts } from "../lib/toast.svelte.js";
import type { CommitDetail, FileDiff, GraphCommit } from "../lib/types.js";
import RepoView, { COMMIT_READ_MOMENT_MS } from "./RepoView.svelte";

let host: RepositoryReadHost;

beforeEach(() => {
	_resetToasts();
	host = new RepositoryReadHost();
	host.install();
	installDomPolyfills({ viewportHeight: 200 });
});

afterEach(() => {
	vi.useRealTimers();
	_resetToasts();
	cleanup();
	host.dispose();
	restoreDomPolyfills();
});

describe("RepoView review jumps", () => {
	beforeEach(() => {
		const review = aReview({ thread_count: 3, unresolved_count: 3 });
		host.seedResponse("list_reviews", [review]);
		host.seedResponse("get_active_review", review.id);
		host.seedResponse("list_session_commits", [
			aSessionCommit({ oid: "first" }),
			aSessionCommit({ oid: "second" }),
		]);
		host.seedResponse("list_threads", [
			aLineThread({ commitOid: "first", filePath: "first.txt", line: 2 }),
			aLineThread({ commitOid: "second", filePath: "second.txt", line: 1 }),
			aPinnedThread({
				id: "pin",
				filePath: "current.txt",
				startLine: 3,
				endLine: 3,
				resolvedStartLine: 3,
			}),
		]);
		host.seedResponse("open_current_file", [fileDiff("current")]);
		host.seedResponse("resolve_threads", []);
	});

	it("opens the thread's file once its machine reconnects", async () => {
		const view = await openRepository({ repoPath: "tailnet://delta/repo" });
		await view.rerender({ reviewActive: true });
		seedCommit("second");
		const detail = host.holdNextReply("get_commit_detail");
		await jumpToReviewLine(1);
		await detail.entered;
		const machine = { machine: "delta", reason: null, needs_a_change: false };
		view.connections.heard({ ...machine, connected: false });
		detail.reject({ code: "connection_ended", message: "connection ended" });
		await drainReplies();

		view.connections.heard({ ...machine, connected: true });

		expect(await screen.findByText("second file content")).toBeVisible();
	});

	it.each([
		["returning to the panel", () => host.emit("review-show-panel", null)],
		[
			"leaving review",
			(view: Awaited<ReturnType<typeof openRepository>>) =>
				view.rerender({ reviewActive: false }),
		],
	] as const)(
		"keeps the previous file if a thread's commit answers after %s",
		async (_action, dismiss) => {
			const view = await openRepository();
			await openFileOf("third");
			await view.rerender({ reviewActive: true });
			seedCommit("second");
			const detail = host.holdNextReply("get_commit_detail");
			await jumpToReviewLine(1);
			await detail.entered;

			await dismiss(view);
			detail.release(detailFor("second"));
			await drainReplies();
			await view.rerender({ reviewActive: false });

			expect(screen.getByText("third file content")).toBeVisible();
			expect(commitRow("third")).toHaveAttribute("aria-selected", "true");
		},
	);

	it("keeps a newly shown review on screen when the old thread's commit answers", async () => {
		host.seedResponse("list_reviews", [
			aReview({ thread_count: 3, unresolved_count: 3 }),
			aReview({ id: "another", title: "Another review" }),
		]);
		const view = await openRepository();
		await view.rerender({ reviewActive: true });
		seedCommit("second");
		const detail = host.holdNextReply("get_commit_detail");
		await jumpToReviewLine(1);
		await detail.entered;

		await fireEvent.click(screen.getByLabelText("Show review another"));
		detail.release(detailFor("second"));
		await vi.dynamicImportSettled();
		await drainReplies();

		expect(host.count("diff_commit_file")).toBe(0);
		expect(
			screen.getByRole("region", { name: "Review threads" }),
		).toBeVisible();
		expect(screen.queryByText("second file content")).toBeNull();
	});

	it("reuses a pending commit read for a thread without loading the pager's file", async () => {
		const view = await openRepository();
		await openFileOf("third");
		seedCommit("second");
		host.seedResponse("list_commit_files", [
			fileDiff("third"),
			fileDiff("second"),
		]);
		const detail = host.holdNextReply("get_commit_detail");
		await clickCommit("second");
		await detail.entered;
		await view.rerender({ reviewActive: true });

		await jumpToReviewLine(1);
		detail.release(detailFor("second"));

		expect(await screen.findByText("second file content")).toBeVisible();
		const requests = host.requests.filter(({ args }) => args.oid === "second");
		expect(
			requests.filter(({ cmd }) => cmd === "get_commit_detail"),
		).toHaveLength(1);
		expect(
			requests
				.filter(({ cmd }) => cmd === "diff_commit_file")
				.map(({ args }) => args.filePath),
		).toEqual(["second.txt"]);
	});

	it("replaces an empty commit with a thread's pinned file", async () => {
		const view = await openRepository();
		await openFileOf("first");
		seedCommit("second");
		host.seedResponse("list_commit_files", []);
		await clickCommit("second");
		await screen.findByText("This commit has no changes");
		await view.rerender({ reviewActive: true });

		await jumpToReviewLine(3);

		expect(await screen.findByText("current file content")).toBeVisible();
	});

	it("closes a pin opened over a commit diff with one Escape", async () => {
		const view = await openRepository();
		await openFileOf("third");
		await view.rerender({ reviewActive: true });
		await jumpToReviewLine(3);
		await screen.findByText("current file content");

		await fireEvent.keyDown(window, { key: "Escape" });

		expect(
			screen.getByRole("region", { name: "Review threads" }),
		).toBeVisible();
	});

	it("replaces a pinned file so one Escape closes the commit diff", async () => {
		const view = await openRepository();
		await view.rerender({ reviewActive: true });
		await jumpToReviewLine(3);
		await screen.findByText("current file content");
		await host.emit("review-show-panel", null);
		seedCommit("second");
		await jumpToReviewLine(1);
		await screen.findByText("second file content");

		await fireEvent.keyDown(window, { key: "Escape" });

		expect(
			screen.getByRole("region", { name: "Review threads" }),
		).toBeVisible();
	});

	it("keeps the graph selection when a commit header supersedes a pending thread", async () => {
		const view = await openRepository();
		await view.rerender({
			reviewActive: true,
			onleavereview: () => void view.rerender({ reviewActive: false }),
		});
		seedCommit("second");
		const detail = host.holdNextReply("get_commit_detail");
		await jumpToReviewLine(1);
		await detail.entered;
		seedCommit("first");

		await fireEvent.click(screen.getByLabelText("Jump to commit first"));
		detail.release(detailFor("second"));

		expect(await screen.findByTestId("commit-detail")).toHaveTextContent(
			"first change",
		);
	});

	it("keeps the newer thread's file when the earlier commit answers last", async () => {
		const view = await openRepository();
		await view.rerender({ reviewActive: true });
		seedCommit("first");
		const earlier = host.holdNextReply("get_commit_detail");
		await jumpToReviewLine(2);
		await earlier.entered;
		seedCommit("second");
		await jumpToReviewLine(1);
		await screen.findByText("second file content");

		earlier.release(detailFor("first"));
		await drainReplies();

		expect(screen.getByTestId("diff-path")).toHaveAttribute(
			"data-path",
			"second.txt",
		);
		expect(screen.getByText("second file content")).toBeVisible();
	});

	it("keeps navigating from the open diff if the thread's commit cannot load", async () => {
		const view = await openRepository();
		await openFileOf("third");
		await view.rerender({ reviewActive: true });
		seedCommit("second");
		const detail = host.holdNextReply("get_commit_detail");
		await jumpToReviewLine(1);
		await detail.entered;

		detail.reject({ code: "git_error", message: "commit unavailable" });
		await drainReplies();

		expect(screen.getByText("third file content")).toBeVisible();
		await view.rerender({ reviewActive: false });
		await selectCommit("first");
		expect(await screen.findByText("first file content")).toBeVisible();
	});

	it("reads only the thread's file when jumping from a different diff", async () => {
		const view = await openRepository();
		await openFileOf("third");
		await view.rerender({ reviewActive: true });
		seedCommit("second");
		host.seedResponse("list_commit_files", [
			fileDiff("third"),
			fileDiff("second"),
		]);

		await jumpToReviewLine(1);
		await screen.findByText("second file content");

		const reads = host.requests.filter(
			({ cmd, args }) => cmd === "diff_commit_file" && args.oid === "second",
		);
		expect(reads.map(({ args }) => args.filePath)).toEqual(["second.txt"]);
	});

	it("shows the thread when the rewritten commit no longer changes its file", async () => {
		const view = await openRepository();
		await view.rerender({ reviewActive: true });
		seedCommit("second");
		host.seedResponse("list_commit_files", [fileDiff("other")]);
		const diff = host.holdNextReply("diff_commit_file");
		await jumpToReviewLine(1);
		await diff.entered;
		await screen.findByText("Loading diff…");

		diff.release([]);
		await drainReplies();

		expect(
			screen.getByRole("region", { name: "No changes to show" }),
		).toBeVisible();
		expect(screen.getByRole("article")).toHaveTextContent("check second.txt");
	});
});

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
			await openRepository();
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
		await openRepository();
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
		await openRepository();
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
		await openRepository();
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
		seedBranch();
		host.seedResponse("get_status", {
			unstaged: [one, two],
			staged: [],
			conflicted: [],
		});
		host.seedResponse("diff_unstaged", [one]);
		await openRepository();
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
		seedCommit("first");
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
			await openRepository();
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
		await openRepository();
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
		await openRepository();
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
			await openRepository();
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
			await openRepository();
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
			await openRepository();
			await fireEvent.click(await screen.findByText(file.path));
			const status = host.holdNextReply("get_status");

			await clickStageHunk();
			await status.entered;
			status.reject(rejection);
			await drainReplies();
		}
	});
});

describe("review file finder", () => {
	it("preserves the query through startup review hydration", async () => {
		const restored = aReview({ title: "Restored review" });
		const other = aReview({ id: "OTHER001", title: "Other review" });
		host.seedResponse("list_reviews", [restored, other]);
		host.seedResponse("get_active_review", restored.id);
		const initialReview = host.holdNextReply("get_active_review");
		const view = await openRepository();
		await initialReview.entered;
		await view.rerender({ reviewActive: true });
		const files = host.holdNextReply("list_tracked_files");
		await fireEvent.click(await screen.findByText(/Comment on a file/));
		await files.entered;
		const input = screen.getByRole("combobox", { name: /Find a tracked file/ });
		await fireEvent.input(input, { target: { value: "second" } });

		initialReview.release(restored.id);
		await drainReplies();
		files.release([
			{ path: "first.txt", changed: false },
			{ path: "second.txt", changed: false },
		]);

		expect(input).toHaveFocus();
		expect(input).toHaveValue("second");
		expect(
			await screen.findByRole("option", { name: "second.txt" }),
		).toBeVisible();
		expect(screen.queryByRole("option", { name: "first.txt" })).toBeNull();

		await fireEvent.click(
			screen.getByRole("button", { name: `Show review ${other.id}` }),
		);

		expect(
			screen.queryByRole("combobox", { name: /Find a tracked file/ }),
		).toBeNull();
	});

	it("accepts a query while the tracked files are loading", async () => {
		const view = await openRepository();
		await view.rerender({ reviewActive: true });
		const files = host.holdNextReply("list_tracked_files");
		await fireEvent.click(await screen.findByText(/Comment on a file/));
		await files.entered;

		const input = screen.getByRole("combobox", { name: /Find a tracked file/ });
		expect(input).toHaveFocus();
		await fireEvent.input(input, { target: { value: "second" } });
		await fireEvent.keyDown(input, { key: "ArrowDown" });
		files.release([
			{ path: "first.txt", changed: false },
			{ path: "second.txt", changed: false },
		]);

		expect(
			await screen.findByRole("option", { name: "second.txt", selected: true }),
		).toBeVisible();
		expect(screen.queryByRole("option", { name: "first.txt" })).toBeNull();
		expect(input).toHaveFocus();
	});

	it("keeps a dismissed finder closed when an older listing fails", async () => {
		const view = await openRepository();
		await view.rerender({ reviewActive: true });
		const files = host.holdNextReply("list_tracked_files");
		await fireEvent.click(await screen.findByText(/Comment on a file/));
		await files.entered;

		await fireEvent.keyDown(
			screen.getByRole("combobox", { name: /Find a tracked file/ }),
			{ key: "Escape" },
		);
		files.reject({ code: "not_open", message: "Repository closed" });
		await drainReplies();

		expect(
			screen.queryByRole("dialog", { name: "Comment on a file" }),
		).toBeNull();
		expect(toasts.items).toEqual([]);
	});

	it("drops an older listing when leaving and returning to the review tab", async () => {
		const view = await openRepository();
		await view.rerender({ reviewActive: true });
		const older = host.holdNextReply("list_tracked_files");
		await fireEvent.click(await screen.findByText(/Comment on a file/));
		await older.entered;

		await view.rerender({ tabActive: false, reviewActive: false });
		await view.rerender({ tabActive: true, reviewActive: true });
		host.seedResponse("list_tracked_files", [
			{ path: "current.txt", changed: false },
		]);
		await fireEvent.click(await screen.findByText(/Comment on a file/));
		const input = screen.getByRole("combobox", { name: /Find a tracked file/ });
		await screen.findByRole("option", { name: "current.txt" });
		older.release([{ path: "stale.txt", changed: false }]);
		await drainReplies();

		expect(screen.queryByRole("option", { name: "stale.txt" })).toBeNull();
		expect(screen.getByRole("option", { name: "current.txt" })).toBeVisible();
		expect(input).toHaveFocus();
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
		const view = await openRepository();
		await view.rerender({ reviewActive: true });
		await fireEvent.click(await screen.findByText(/Comment on a file/));
		await fireEvent.click(
			await screen.findByRole("option", { name: "current.txt" }),
		);
	}
});

describe("RepoView commit selection", () => {
	it("keeps the open diff through a failed file history selection", async () => {
		await openRepository();
		await openFileOf("third");
		host.seedResponse("path_history", {
			commits: [{ oid: "second", summary: "prior revision" }],
			next: null,
			revision: 1,
		});
		const files = within(screen.getByTestId("commit-detail"));
		await fireEvent.contextMenu(files.getByText("third.txt"));
		const label = "Show commits touching this path";
		await waitFor(() =>
			expect(host.contextMenu.items()).toContainEqual({ label, enabled: true }),
		);
		host.contextMenu.choose(label);
		seedCommit("second");
		const detail = host.holdNextReply("get_commit_detail");
		await fireEvent.click(await screen.findByText("prior revision"));
		await detail.entered;

		detail.reject({ code: "git_error", message: "commit unavailable" });
		await drainReplies();
		await selectCommit("first");

		expect(await screen.findByText("first file content")).toBeVisible();
	});

	it("opens a comparison file before totals arrive and keeps it open if they fail", async () => {
		await openRepository();
		await selectCommit("first");
		await screen.findByText("first.txt");
		const totals = host.holdNextReply("compare_stat");

		await compareCommit("first", "third", [hunkless("comparison")]);
		await openComparisonFile("comparison", "compared content");
		totals.reject({ code: "git_error", message: "statistics unavailable" });
		await drainReplies();

		expect(screen.getByText("compared content")).toBeVisible();
		expect(toasts.items).toEqual([]);
	});

	it("keeps the reversed totals when the original comparison finishes last", async () => {
		await openRepository();
		await selectCommit("first");
		await screen.findByText("first.txt");
		const forward = host.holdNextReply("compare_stat");
		await compareCommit("first", "third", [hunkless("comparison")]);

		seedComparison([hunkless("reversed")]);
		const reversed = host.holdNextReply("compare_stat");
		const base = host.holdNextReply("get_commit_detail");
		const target = host.holdNextReply("get_commit_detail");
		await fireEvent.click(
			screen.getByRole("button", { name: "Swap comparison direction" }),
		);
		await base.entered;
		await target.entered;
		base.release(detailFor("third"));
		target.release(detailFor("first"));
		expect(await reversed.entered).toMatchObject({
			baseOid: "third",
			targetOid: "first",
		});
		expect(await screen.findByText("reversed.txt")).toBeVisible();
		reversed.release({ files_changed: 1, insertions: 7, deletions: 19 });
		await screen.findByText("+7");
		forward.release({ files_changed: 1, insertions: 19, deletions: 7 });
		await drainReplies();

		expect(screen.getByText("+7")).toBeVisible();
		expect(screen.getByText("−19")).toBeVisible();
		expect(screen.queryByText("+19")).toBeNull();
	});

	it("opens a shared file against the visible pair and switches it with the new header", async () => {
		await openRepository();
		await selectCommit("first");
		await screen.findByText("first.txt");
		await compareCommit("first", "second", [hunkless("shared")]);
		const files = host.holdNextReply("list_compare_files");
		const base = host.holdNextReply("get_commit_detail");
		const target = host.holdNextReply("get_commit_detail");
		await fireEvent.click(commitRow("third"), { metaKey: true });
		await files.entered;

		const diff = host.holdNextReply("diff_compare_file");
		await fireEvent.click(screen.getByText("shared.txt"));
		expect(await diff.entered).toMatchObject({
			baseOid: "first",
			targetOid: "second",
		});
		diff.release([loadedFile("shared", "second payload")]);
		await screen.findByText("second payload");
		expect(screen.getByTestId("compare-header")).toHaveTextContent(
			"second change",
		);

		host.seedResponse("diff_compare_file", [
			loadedFile("shared", "third payload"),
		]);
		files.release([hunkless("shared")]);
		base.release(detailFor("first"));
		target.release(detailFor("third"));
		await within(screen.getByTestId("compare-header")).findByText(
			"third change",
		);
		expect(await screen.findByText("third payload")).toBeVisible();
		expect(screen.queryByText("second payload")).toBeNull();
	});

	it("skips line counts when the comparison closes before the list arrives", async () => {
		await openRepository();
		await selectCommit("first");
		await screen.findByText("first.txt");
		const list = host.holdNextReply("list_compare_files");
		await fireEvent.click(commitRow("second"), { metaKey: true });
		await list.entered;
		await fireEvent.keyDown(window, { key: "Escape" });

		list.release([hunkless("abandoned")]);
		await drainReplies();

		expect(screen.queryByTestId("compare-header")).toBeNull();
		expect(host.count("compare_stat")).toBe(0);
	});

	it("keeps a newer comparison after an older ref lookup resolves", async () => {
		seedBranch();
		await openRepository();
		await selectCommit("first");
		await screen.findByText("first.txt");
		const ref = host.holdNextReply("resolve_ref");
		await fireEvent.click(await screen.findByText("topic"));
		await ref.entered;
		await compareCommit("first", "third");

		seedCommit("second");
		ref.release("second");
		await drainReplies();

		expect(screen.getByTestId("compare-header")).toHaveTextContent(
			"first change",
		);
		expect(screen.getByTestId("compare-header")).toHaveTextContent(
			"third change",
		);
	});

	it("keeps a newer comparison-file selection after an older ref lookup resolves", async () => {
		seedBranch();
		await openRepository();
		await selectCommit("first");
		await screen.findByText("first.txt");
		await compareCommit("first", "third", [fileDiff("comparison")]);
		const ref = host.holdNextReply("resolve_ref");
		await fireEvent.click(await screen.findByText("topic"));
		await ref.entered;
		host.seedResponse("diff_compare_file", [fileDiff("comparison")]);
		await fireEvent.click(screen.getByText("comparison.txt"));
		await screen.findByText("comparison file content");

		seedCommit("second");
		ref.release("second");
		await drainReplies();

		expect(screen.getByText("comparison file content")).toBeVisible();
		expect(screen.getByTestId("compare-header")).toHaveTextContent(
			"third change",
		);
	});

	describe("comparison file content mode", () => {
		it("renders from the empty tree when the selected range includes the root", async () => {
			await openRepository();
			await selectCommit("first");
			await screen.findByText("first.txt");
			const markdown = { ...fileDiff("guide"), path: "guide.md" };
			seedComparison([markdown]);
			host.seedResponse("get_commit_detail", {
				...detailFor("first"),
				parent_oids: ["second"],
			});
			host.seedResponse("diff_compare_file", [markdown]);

			await fireEvent.click(commitRow("third"), { shiftKey: true });
			await fireEvent.click(await screen.findByText("guide.md"));
			const rendered = host.holdNextReply("render_markdown_diff");
			await fireEvent.click(await screen.findByTitle("Show rendered markdown"));

			expect(await rendered.entered).toMatchObject({
				beforeRev: { type: "empty" },
				afterRev: { type: "commit", oid: "first" },
			});
			rendered.release({ rows: [], changedLines: [], whitespaceOnly: false });
		});

		it("renders the comparison revisions after leaving a current-file review", async () => {
			const markdown = { ...fileDiff("comparison"), path: "guide.md" };
			host.seedResponse("list_tracked_files", [
				{ path: "current.txt", changed: false },
			]);
			host.seedResponse("open_current_file", [fileDiff("current")]);
			host.seedResponse("diff_compare_file", [markdown]);
			const view = await openRepository();
			await selectCommit("first");
			await screen.findByText("first.txt");
			await compareCommit("first", "third", [markdown]);

			await view.rerender({ reviewActive: true });
			await fireEvent.click(await screen.findByText(/Comment on a file/));
			await fireEvent.click(
				await screen.findByRole("option", { name: "current.txt" }),
			);
			await screen.findByText("current file content");
			await view.rerender({ reviewActive: false });
			await fireEvent.click(await screen.findByText("guide.md"));
			const rendered = host.holdNextReply("render_markdown_diff");
			await fireEvent.click(await screen.findByTitle("Show rendered markdown"));

			expect(await rendered.entered).toMatchObject({
				beforeRev: { type: "commit", oid: "first" },
				afterRev: { type: "commit", oid: "third" },
			});
			rendered.release({ rows: [], changedLines: [], whitespaceOnly: false });
		});

		it("hides a retained comparison hunk payload while that file's full content loads", async () => {
			const view = await openRepository();
			await selectCommit("first");
			await screen.findByText("first.txt");
			await compareCommit("first", "third", [hunkless("one"), hunkless("two")]);
			await openComparisonFile("one", "one hunk");
			await openComparisonFile("two", "two hunk");
			host.seedResponse("diff_compare_file", [loadedFile("two", "two full")]);
			await view.rerender({ contentMode: "full" });
			await screen.findByText("two full");
			const pending = host.holdNextReply("diff_compare_file");

			await fireEvent.click(screen.getByText("one.txt"));
			await pending.entered;

			expect(screen.queryByText("one hunk")).toBeNull();
			expect(screen.getByText("Loading diff…")).toBeTruthy();
		});

		it("keeps a comparison file on screen while it reloads in the same mode", async () => {
			await openRepository();
			await selectCommit("first");
			await screen.findByText("first.txt");
			await compareCommit("first", "third", [hunkless("one")]);
			await openComparisonFile("one", "one original");
			const pending = host.holdNextReply("diff_compare_file");

			await fireEvent.click(screen.getByTitle("Ignore whitespace changes"));
			await pending.entered;

			expect(screen.getByText("one original")).toBeVisible();
		});
	});

	it("keeps a comparison swap after an older ref lookup resolves", async () => {
		seedBranch();
		await openRepository();
		await selectCommit("first");
		await screen.findByText("first.txt");
		await compareCommit("first", "third");
		const ref = host.holdNextReply("resolve_ref");
		await fireEvent.click(await screen.findByText("topic"));
		await ref.entered;
		const base = host.holdNextReply("get_commit_detail");
		const target = host.holdNextReply("get_commit_detail");
		await fireEvent.click(
			screen.getByRole("button", { name: "Swap comparison direction" }),
		);
		await base.entered;
		await target.entered;
		base.release(detailFor("third"));
		target.release(detailFor("first"));
		await drainReplies();

		seedCommit("second");
		ref.release("second");
		await drainReplies();

		expect(screen.getByTestId("compare-header")).toHaveTextContent(
			"third change",
		);
		expect(
			host.requests.filter(({ cmd }) => cmd === "list_compare_files").at(-1)
				?.args,
		).toMatchObject({ baseOid: "third", targetOid: "first" });
	});

	it("keeps a comparison closed after an older ref lookup resolves", async () => {
		seedBranch();
		await openRepository();
		await selectCommit("first");
		await screen.findByText("first.txt");
		await compareCommit("first", "third");
		const ref = host.holdNextReply("resolve_ref");
		await fireEvent.click(await screen.findByText("topic"));
		await ref.entered;
		await fireEvent.click(
			screen.getByRole("button", { name: "Close comparison" }),
		);
		await screen.findByText("first.txt");

		seedCommit("second");
		ref.release("second");
		await drainReplies();

		expect(screen.queryByTestId("compare-header")).toBeNull();
		expect(screen.getByTestId("commit-detail")).toHaveTextContent(
			"first change",
		);
	});

	it("finishes pending anchor metadata while a comparison owns navigation", async () => {
		await openRepository();
		const anchor = host.holdNextReply("get_commit_detail");
		await selectCommit("first");
		await anchor.entered;
		await compareCommit("first", "third");

		anchor.release(detailFor("first"));
		await drainReplies();
		await fireEvent.click(
			screen.getByRole("button", { name: "Close comparison" }),
		);

		expect(await screen.findByText("first.txt")).toBeVisible();
		expect(screen.getByTestId("commit-detail")).toHaveTextContent(
			"first change",
		);
	});

	it("keeps a newer row selection after an older ref lookup resolves", async () => {
		seedBranch();
		await openRepository();
		const ref = host.holdNextReply("resolve_ref");
		await fireEvent.click(await screen.findByText("topic"));
		await ref.entered;
		await selectCommit("second");
		await screen.findByText("second.txt");

		seedCommit("first");
		ref.release("first");
		await drainReplies();

		expect(commitRow("second")).toHaveAttribute("aria-selected", "true");
		expect(screen.getByTestId("commit-detail")).toHaveTextContent(
			"second change",
		);
	});

	it("does not scroll an obsolete ref selection after its metadata finishes", async () => {
		seedBranch();
		const view = await openRepository();
		const scrolls = recordGraphScrolls(view.container);
		const detail = host.holdNextReply("get_commit_detail");
		seedCommit("first");
		await fireEvent.click(await screen.findByText("topic"));
		await detail.entered;
		await selectCommit("second");
		await screen.findByText("second.txt");

		detail.release(detailFor("first"));
		await drainReplies();

		expect(scrolls).toEqual([]);
		expect(commitRow("second")).toHaveAttribute("aria-selected", "true");
	});

	it("keeps the selected commit when its ref is clicked again", async () => {
		seedBranch();
		await openRepository();
		seedCommit("first");
		await fireEvent.click(await screen.findByText("topic"));
		await screen.findByText("first.txt");

		await fireEvent.click(screen.getByText("topic"));
		await drainReplies();

		expect(screen.getByTestId("commit-detail")).toHaveTextContent(
			"first change",
		);
		expect(commitRow("first")).toHaveAttribute("aria-selected", "true");
	});

	it("shows the open diff over the review panel when the selected commit's ref is clicked", async () => {
		seedBranch();
		const view = await openRepository();
		seedCommit("first");
		await fireEvent.click(await screen.findByText("topic"));
		await fireEvent.click(await screen.findByText("first.txt"));
		await screen.findByText("first file content");
		await view.rerender({ reviewActive: true });
		const reviewPanelPrompt = await screen.findByText(/Comment on a file/);

		await fireEvent.click(screen.getByText("topic"));
		await drainReplies();

		expect(reviewPanelPrompt).not.toBeVisible();
		expect(screen.getByText("first file content")).toBeVisible();
	});

	it("does not scroll an obsolete review jump after its metadata finishes", async () => {
		host.seedResponse("list_session_commits", [
			aSessionCommit({
				oid: "first",
				short_oid: "first",
				summary: "first change",
			}),
		]);
		const view = await openRepository();
		await view.rerender({
			reviewActive: true,
			onleavereview: () => void view.rerender({ reviewActive: false }),
		});
		const detail = host.holdNextReply("get_commit_detail");
		seedCommit("first");
		await fireEvent.click(await screen.findByLabelText("Jump to commit first"));
		await detail.entered;
		await screen.findAllByTestId("commit-row");
		const scrolls = recordGraphScrolls(view.container);
		await selectCommit("second");
		await screen.findByText("second.txt");

		detail.release(detailFor("first"));
		await drainReplies();

		expect(scrolls).toEqual([]);
		expect(commitRow("second")).toHaveAttribute("aria-selected", "true");
	});

	it("keeps a ref navigation that is still resolving when the search answers", async () => {
		seedBranch();
		await openRepository();
		const searchReply = host.holdNextReply("search_commits");
		const ref = host.holdNextReply("resolve_ref");
		await startSearch("change");
		await searchReply.entered;

		await fireEvent.click(screen.getByText("topic"));
		await ref.entered;
		seedCommit("second");
		searchReply.release([{ oid: "second" }]);
		await drainReplies();

		expect(screen.getByText("1 of 1")).toBeVisible();
		expect(commitRow("second")).toHaveAttribute("aria-selected", "false");
		seedCommit("first");
		ref.release("first");
		expect(await screen.findByText("first.txt")).toBeVisible();
	});

	it("keeps the detail pane cleared when a search answers after Escape", async () => {
		await openRepository();
		await selectCommit("first");
		await screen.findByText("first.txt");
		const searchReply = host.holdNextReply("search_commits");
		await startSearch("change");
		await searchReply.entered;
		seedCommit("second");

		screen.getByPlaceholderText("Search commits…").blur();
		await fireEvent.keyDown(window, { key: "Escape" });
		searchReply.release([{ oid: "second" }]);
		await drainReplies();

		expect(screen.getByText("1 of 1")).toBeVisible();
		expect(screen.queryByTestId("commit-detail")).toBeNull();
	});

	it.each(["Next match", "Enter"])(
		"keeps the sole search result selected after $0",
		async (gesture) => {
			await openRepository();
			seedCommit("first");
			host.seedResponse("search_commits", [{ oid: "first" }]);
			await host.emit("search-toggle", null);
			const search = await screen.findByPlaceholderText("Search commits…");
			vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
			await fireEvent.input(search, { target: { value: "first" } });
			await vi.advanceTimersByTimeAsync(200);
			vi.useRealTimers();
			await screen.findByText("first.txt");

			if (gesture === "Enter")
				await fireEvent.keyDown(search, { key: "Enter" });
			else
				await fireEvent.click(
					screen.getByRole("button", { name: "Next match" }),
				);
			await drainReplies();

			expect(screen.getByTestId("commit-detail")).toHaveTextContent(
				"first change",
			);
			expect(commitRow("first")).toHaveAttribute("aria-selected", "true");
		},
	);

	it("shows usable files and details before optional statistics finish", async () => {
		const statistics = host.holdNextReply("commit_stat");
		await openRepository();

		await selectCommit("first");
		await statistics.entered;

		expect(await screen.findByText("first.txt")).toBeVisible();
		expect(screen.getByTestId("commit-detail")).toHaveTextContent(
			"first change",
		);
		expect(
			within(screen.getByTestId("commit-detail")).queryByText("+17"),
		).toBeNull();
	});

	it("opens the selected commit's file while its statistics are pending", async () => {
		host.holdNextReply("commit_stat");
		await openRepository();
		await selectCommit("first");

		await fireEvent.click(await screen.findByText("first.txt"));

		expect(await screen.findByText("first file content")).toBeVisible();
	});

	it("adds statistics to the already usable selected commit", async () => {
		const statistics = host.holdNextReply("commit_stat");
		await openRepository();
		await selectCommit("first");
		await screen.findByText("first.txt");

		statistics.release({ files_changed: 1, insertions: 17, deletions: 2 });

		expect(
			await within(screen.getByTestId("commit-detail")).findByText("+17"),
		).toBeVisible();
	});

	it("shows a pressed commit as selected before its metadata arrives, over the details it had", async () => {
		await openRepository();
		await selectCommit("first");
		await within(await screen.findByTestId("commit-detail")).findByText("+17");
		const files = host.holdNextReply("list_commit_files");

		await selectCommit("second");
		await files.entered;
		await drainReplies();

		expect(commitRow("second")).toHaveAttribute("aria-selected", "true");
		expect(commitRow("first")).toHaveAttribute("aria-selected", "false");
		expect(screen.getByTestId("commit-detail")).toHaveTextContent(
			"first change",
		);
	});

	it("shows a pressed commit as selected before its metadata arrives, with none selected before", async () => {
		await openRepository();
		const detail = host.holdNextReply("get_commit_detail");

		await selectCommit("second");
		await detail.entered;

		expect(commitRow("second")).toHaveAttribute("aria-selected", "true");
		expect(screen.queryByTestId("commit-detail")).toBeNull();
	});

	it("says nothing of its own before the details of the first commit pressed", async () => {
		await openRepository();
		const said = recordStatuses();

		await selectCommit("second");
		await screen.findByText("second.txt");

		expect(said).toEqual([]);
	});

	it("stops showing the uncommitted changes as selected once a commit is pressed", async () => {
		host.seedResponse("get_dirty_counts", {
			staged: 1,
			unstaged: 0,
			conflicted: 0,
		});
		await openRepository();
		const uncommittedChanges = (await screen.findByText("// WIP")).closest(
			'[data-testid="commit-row"]',
		) as HTMLElement;
		const detail = host.holdNextReply("get_commit_detail");

		await selectCommit("second");
		await detail.entered;

		expect(uncommittedChanges).toHaveAttribute("aria-selected", "false");
	});

	it("selects the commit pressed last while an earlier press still loads", async () => {
		await openRepository();
		const earlier = host.holdNextReply("get_commit_detail");
		await selectCommit("second");
		await earlier.entered;

		await selectCommit("third");
		await screen.findByText("third.txt");
		earlier.release(detailFor("second"));
		await drainReplies();

		expect(commitRow("third")).toHaveAttribute("aria-selected", "true");
		expect(commitRow("second")).toHaveAttribute("aria-selected", "false");
	});

	describe("when the pressed commit's metadata is refused", () => {
		const refusal = {
			code: "git_error",
			message: "The object could not be read.",
		};

		it("returns the selection to the commit it was on and says why", async () => {
			await openRepository();
			await selectCommit("first");
			await screen.findByText("first.txt");
			const detail = host.holdNextReply("get_commit_detail");
			await selectCommit("second");
			await detail.entered;

			detail.reject(refusal);
			await drainReplies();

			expect(commitRow("first")).toHaveAttribute("aria-selected", "true");
			expect(commitRow("second")).toHaveAttribute("aria-selected", "false");
			expect(screen.getByTestId("commit-detail")).toHaveTextContent(
				"first change",
			);
			expect(toasts.items.map(({ message }) => message)).toEqual([
				"The object could not be read.",
			]);
		});

		it("selects no commit when none was selected before", async () => {
			await openRepository();
			const detail = host.holdNextReply("get_commit_detail");
			await selectCommit("second");
			await detail.entered;

			detail.reject(refusal);
			await drainReplies();

			expect(commitRow("second")).toHaveAttribute("aria-selected", "false");
			expect(screen.queryByTestId("commit-detail")).toBeNull();
		});

		it("reads the commit again when it is pressed again", async () => {
			await openRepository();
			const detail = host.holdNextReply("get_commit_detail");
			await selectCommit("second");
			await detail.entered;
			detail.reject(refusal);
			await drainReplies();

			await clickCommit("second");

			expect(await screen.findByTestId("commit-detail")).toHaveTextContent(
				"second change",
			);
		});

		describe("because the connection to its machine ended before it answered", () => {
			const ended = {
				code: "connection_ended",
				message: "The connection to delta ended before it answered.",
			};

			it("keeps the commit selected and says it opens once the machine answers", async () => {
				const { connections } = await openRepository({
					repoPath: "tailnet://delta/repo",
				});
				await selectCommit("first");
				await screen.findByText("first.txt");
				const detail = host.holdNextReply("get_commit_detail");
				await selectCommit("second");
				await detail.entered;

				connections.heard({
					machine: "delta",
					connected: false,
					reason: null,
					needs_a_change: false,
				});
				detail.reject(ended);
				await drainReplies();

				expect(commitRow("second")).toHaveAttribute("aria-selected", "true");
				expect(
					screen
						.getByText("Commit second opens once delta answers.")
						.closest('[role="status"]'),
				).not.toBeNull();
				expect(toasts.items).toEqual([]);
			});

			it("reads it again at once while the machine is still connected", async () => {
				await openRepository({ repoPath: "tailnet://delta/repo" });
				await selectCommit("first");
				await screen.findByText("first.txt");
				const detail = host.holdNextReply("get_commit_detail");
				await selectCommit("second");
				await detail.entered;

				detail.reject(ended);
				await drainReplies();

				expect(screen.getByTestId("commit-detail")).toHaveTextContent(
					"second change",
				);
				expect(toasts.items).toEqual([]);
			});

			it("says the commit could not be read when the read made again ends too", async () => {
				await openRepository({ repoPath: "tailnet://delta/repo" });
				await selectCommit("first");
				await screen.findByText("first.txt");
				const detail = host.holdNextReply("get_commit_detail");
				const again = host.holdNextReply("get_commit_detail");
				await selectCommit("second");
				await detail.entered;
				detail.reject(ended);
				await again.entered;

				again.reject(ended);
				await drainReplies();

				expect(commitRow("first")).toHaveAttribute("aria-selected", "true");
				expect(toasts.items.map((toast) => toast.message)).toEqual([
					ended.message,
				]);
			});
		});
	});

	describe("when the pressed commit's read outlasts a moment", () => {
		it("says it is loading that commit in place of the details it showed", async () => {
			const { scheduler } = await openRepository();
			await selectCommit("first");
			await screen.findByText("first.txt");
			const detail = host.holdNextReply("get_commit_detail");
			await selectCommit("second");
			await detail.entered;

			scheduler.advanceBy(COMMIT_READ_MOMENT_MS);
			await tick();

			expect(screen.getByRole("status")).toHaveTextContent(
				"Loading commit second…",
			);
			expect(screen.queryByTestId("commit-detail")).toBeNull();
		});

		it("says so with no commit selected before", async () => {
			const { scheduler } = await openRepository();
			const detail = host.holdNextReply("get_commit_detail");
			await selectCommit("second");
			await detail.entered;

			scheduler.advanceBy(COMMIT_READ_MOMENT_MS);

			expect(await screen.findByText("Loading commit second…")).toHaveRole(
				"status",
			);
		});

		it("says nothing else on the way to it with no commit selected before", async () => {
			const { scheduler } = await openRepository();
			const detail = host.holdNextReply("get_commit_detail");
			const said = recordStatuses();
			await selectCommit("second");
			await detail.entered;

			scheduler.advanceBy(COMMIT_READ_MOMENT_MS);
			await screen.findByText("Loading commit second…");

			expect(said).toEqual(["Loading commit second…"]);
		});

		it("shows the details once they arrive", async () => {
			const { scheduler } = await openRepository();
			const detail = host.holdNextReply("get_commit_detail");
			await selectCommit("second");
			await detail.entered;
			scheduler.advanceBy(COMMIT_READ_MOMENT_MS);
			await tick();

			detail.release(detailFor("second"));

			expect(await screen.findByTestId("commit-detail")).toHaveTextContent(
				"second change",
			);
			expect(screen.queryByRole("status")).toBeNull();
		});

		it("goes from the sign to the details with nothing else said between", async () => {
			const { scheduler } = await openRepository();
			await selectCommit("first");
			await screen.findByText("first.txt");
			const detail = host.holdNextReply("get_commit_detail");
			await selectCommit("second");
			await detail.entered;
			scheduler.advanceBy(COMMIT_READ_MOMENT_MS);
			await tick();
			const said = recordStatuses();

			detail.release(detailFor("second"));
			await screen.findByText("second.txt");

			expect(said).toEqual([]);
		});

		it("names the commit pressed last", async () => {
			const { scheduler } = await openRepository();
			const earlier = host.holdNextReply("get_commit_detail");
			await selectCommit("second");
			await earlier.entered;
			scheduler.advanceBy(COMMIT_READ_MOMENT_MS);
			await tick();
			const later = host.holdNextReply("get_commit_detail");

			await selectCommit("third");
			await later.entered;

			expect(await screen.findByText("Loading commit third…")).toHaveRole(
				"status",
			);
		});

		it("steps to the commit under the loading one on J", async () => {
			const { scheduler } = await openRepository();
			const pressed = host.holdNextReply("get_commit_detail");
			await selectCommit("second");
			await pressed.entered;
			scheduler.advanceBy(COMMIT_READ_MOMENT_MS);
			await screen.findByText("Loading commit second…");
			const stepped = host.holdNextReply("get_commit_detail");
			seedCommit("third");

			await fireEvent.keyDown(window, { key: "j" });
			await stepped.entered;

			expect(commitRow("third")).toHaveAttribute("aria-selected", "true");
		});

		it("selects no commit once closed", async () => {
			const { scheduler } = await openRepository();
			await selectCommit("first");
			await screen.findByText("first.txt");
			const detail = host.holdNextReply("get_commit_detail");
			await selectCommit("second");
			await detail.entered;
			scheduler.advanceBy(COMMIT_READ_MOMENT_MS);
			await tick();

			await fireEvent.click(
				screen.getByRole("button", { name: "Close commit detail" }),
			);

			expect(screen.queryByRole("status")).toBeNull();
			expect(commitRow("first")).toHaveAttribute("aria-selected", "false");
			expect(commitRow("second")).toHaveAttribute("aria-selected", "false");
		});

		describe("with a file of the commit it showed open", () => {
			it("says the diff is loading in place of that file", async () => {
				const { scheduler } = await openRepository();
				await openFileOf("first");
				const detail = host.holdNextReply("get_commit_detail");
				seedCommit("second");
				await fireEvent.keyDown(window, { key: "j" });
				await detail.entered;

				scheduler.advanceBy(COMMIT_READ_MOMENT_MS);
				await tick();

				expect(screen.getByText("Loading diff…")).toBeVisible();
				expect(screen.queryByText("first file content")).toBeNull();
			});

			it("says so in place of the sign of a commit that changes no file", async () => {
				const { scheduler } = await openRepository();
				await openFileOf("first");
				seedCommit("second");
				host.seedResponse("list_commit_files", []);
				await fireEvent.keyDown(window, { key: "j" });
				await screen.findByText("This commit has no changes");
				const detail = host.holdNextReply("get_commit_detail");
				seedCommit("third");
				await fireEvent.keyDown(window, { key: "j" });
				await detail.entered;

				scheduler.advanceBy(COMMIT_READ_MOMENT_MS);
				await tick();

				expect(screen.getByText("Loading diff…")).toBeVisible();
			});

			it("goes on showing the file of a comparison made since", async () => {
				const { scheduler } = await openRepository();
				await openFileOf("first");
				const pressed = host.holdNextReply("get_commit_detail");
				await selectCommit("third");
				await pressed.entered;
				await compareCommit("third", "fourth", [fileDiff("comparison")]);
				await openComparisonFile("comparison", "compared content");

				scheduler.advanceBy(COMMIT_READ_MOMENT_MS);
				await tick();

				expect(screen.getByText("compared content")).toBeVisible();
			});

			describe("when the read is refused", () => {
				it("shows that file again", async () => {
					const { scheduler } = await openRepository();
					await openFileOf("first");
					const detail = host.holdNextReply("get_commit_detail");
					seedCommit("second");
					await fireEvent.keyDown(window, { key: "j" });
					await detail.entered;
					scheduler.advanceBy(COMMIT_READ_MOMENT_MS);
					await tick();

					detail.reject({
						code: "git_error",
						message: "The object could not be read.",
					});

					expect(await screen.findByText("first file content")).toBeVisible();
					expect(screen.queryByText("Loading diff…")).toBeNull();
				});
			});
		});

		describe("when the read is refused", () => {
			const refusal = {
				code: "git_error",
				message: "The object could not be read.",
			};

			it("shows the details of the commit the selection returns to", async () => {
				const { scheduler } = await openRepository();
				await selectCommit("first");
				await screen.findByText("first.txt");
				const detail = host.holdNextReply("get_commit_detail");
				await selectCommit("second");
				await detail.entered;
				scheduler.advanceBy(COMMIT_READ_MOMENT_MS);
				await tick();

				detail.reject(refusal);

				expect(await screen.findByTestId("commit-detail")).toHaveTextContent(
					"first change",
				);
				expect(screen.queryByRole("status")).toBeNull();
			});

			it("gives the next press its own moment", async () => {
				const { scheduler } = await openRepository();
				const refused = host.holdNextReply("get_commit_detail");
				await selectCommit("second");
				await refused.entered;
				scheduler.advanceBy(COMMIT_READ_MOMENT_MS);
				await tick();
				refused.reject(refusal);
				await drainReplies();
				const again = host.holdNextReply("get_commit_detail");

				await clickCommit("second");
				await again.entered;
				scheduler.advanceBy(COMMIT_READ_MOMENT_MS - 1);
				await tick();

				expect(screen.queryByRole("status")).toBeNull();
			});
		});
	});

	describe("when the pressed commit's read is over within a moment", () => {
		it("goes on showing the details it showed while the read is under way", async () => {
			const { scheduler } = await openRepository();
			await selectCommit("first");
			await screen.findByText("first.txt");
			const detail = host.holdNextReply("get_commit_detail");
			await selectCommit("second");
			await detail.entered;

			scheduler.advanceBy(COMMIT_READ_MOMENT_MS - 1);
			await tick();

			expect(screen.queryByRole("status")).toBeNull();
			expect(screen.getByTestId("commit-detail")).toHaveTextContent(
				"first change",
			);
		});

		it("goes on showing the file it showed while the read is under way", async () => {
			const { scheduler } = await openRepository();
			await openFileOf("first");
			const detail = host.holdNextReply("get_commit_detail");
			seedCommit("second");
			await fireEvent.keyDown(window, { key: "j" });
			await detail.entered;

			scheduler.advanceBy(COMMIT_READ_MOMENT_MS - 1);
			await tick();

			expect(screen.getByText("first file content")).toBeVisible();
		});

		it("gives the next press its own moment", async () => {
			const { scheduler } = await openRepository();
			const detail = host.holdNextReply("get_commit_detail");
			await selectCommit("second");
			await detail.entered;
			scheduler.advanceBy(COMMIT_READ_MOMENT_MS / 2);
			detail.release(detailFor("second"));
			await screen.findByText("second.txt");
			const later = host.holdNextReply("get_commit_detail");
			await selectCommit("third");
			await later.entered;

			scheduler.advanceBy(COMMIT_READ_MOMENT_MS - 1);
			await tick();

			expect(screen.queryByRole("status")).toBeNull();
		});
	});

	it("keeps a newer working-file selection when pending commit metadata arrives", async () => {
		host.seedResponse("get_status", {
			unstaged: [{ path: "working.txt", status: "Modified", is_binary: false }],
			staged: [],
			conflicted: [],
		});
		host.seedResponse("diff_unstaged", [fileDiff("working")]);
		await openRepository();
		await screen.findByText("working.txt");
		const detail = host.holdNextReply("get_commit_detail");
		await selectCommit("first");
		await detail.entered;

		await fireEvent.click(screen.getByText("working.txt"));
		await screen.findByText("working file content");
		detail.release(detailFor("first"));
		await drainReplies();

		expect(screen.getByText("working file content")).toBeVisible();
		expect(screen.queryByTestId("commit-detail")).toBeNull();
	});

	it("keeps a newly opened displayed-commit file when pending metadata arrives", async () => {
		await openRepository();
		await selectCommit("first");
		await screen.findByText("first.txt");
		const detail = host.holdNextReply("get_commit_detail");
		await selectCommit("second");
		await detail.entered;
		host.seedResponse("diff_commit_file", [fileDiff("first")]);

		await fireEvent.click(screen.getByText("first.txt"));
		await screen.findByText("first file content");
		detail.release(detailFor("second"));
		await drainReplies();

		expect(screen.getByText("first file content")).toBeVisible();
		expect(screen.getByTestId("commit-detail")).toHaveTextContent(
			"first change",
		);
	});

	it("keeps a current-source file selected after pending commit metadata arrives", async () => {
		host.seedResponse("list_tracked_files", [
			{ path: "current.txt", changed: false },
		]);
		host.seedResponse("open_current_file", [fileDiff("current")]);
		const view = await openRepository();
		const detail = host.holdNextReply("get_commit_detail");
		await selectCommit("first");
		await detail.entered;
		await view.rerender({ reviewActive: true });
		await fireEvent.click(await screen.findByText(/Comment on a file/));

		await fireEvent.click(
			await screen.findByRole("option", { name: "current.txt" }),
		);
		await screen.findByText("current file content");
		detail.release(detailFor("first"));
		await drainReplies();
		await view.rerender({ reviewActive: false });
		await screen.findByRole("button", { name: "Commit" });

		expect(screen.getByText("current file content")).toBeVisible();
		expect(screen.queryByTestId("commit-detail")).toBeNull();
	});

	it("compares against the displayed selection from its context menu", async () => {
		await openRepository();
		await selectCommit("first");
		await screen.findByText("first.txt");
		const pending = host.holdNextReply("get_commit_detail");
		await selectCommit("second");
		await pending.entered;
		seedComparison();
		const base = host.holdNextReply("get_commit_detail");
		const target = host.holdNextReply("get_commit_detail");
		await fireEvent.contextMenu(commitRow("second"));
		await waitFor(() =>
			expect(host.contextMenu.items()).toContainEqual({
				label: "Compare with selected commit",
				enabled: true,
			}),
		);

		host.contextMenu.choose("Compare with selected commit");
		await drainReplies();

		expect(
			host.requests.filter(({ cmd }) => cmd === "list_compare_files").at(-1)
				?.args,
		).toMatchObject({ baseOid: "first", targetOid: "second" });
		base.release(detailFor("first"));
		target.release(detailFor("second"));
		await screen.findByTestId("compare-header");
		pending.release(detailFor("second"));
		await drainReplies();
		expect(screen.getByTestId("compare-header")).toHaveTextContent(
			"first change",
		);
		expect(screen.getByTestId("compare-header")).toHaveTextContent(
			"second change",
		);
	});

	it("keeps a newer comparison when an earlier plain selection finishes", async () => {
		await openRepository();
		await selectCommit("first");
		await screen.findByText("first.txt");
		await compareCommit("first", "second");
		const pending = host.holdNextReply("get_commit_detail");
		await selectCommit("third");
		await pending.entered;
		await compareCommit("third", "fourth");

		pending.release(detailFor("third"));
		await drainReplies();

		expect(screen.getByTestId("compare-header")).toHaveTextContent(
			"third change",
		);
		expect(screen.getByTestId("compare-header")).toHaveTextContent(
			"fourth change",
		);
	});

	it.each([
		{ key: "ArrowDown", start: "first", end: "third" },
		{ key: "j", start: "first", end: "third" },
		{ key: "ArrowUp", start: "third", end: "first" },
		{ key: "k", start: "third", end: "first" },
	])(
		"advances twice with $key while metadata is pending",
		async ({ key, start, end }) => {
			await openRepository();
			await selectCommit(start);
			await screen.findByText(`${start}.txt`);
			const second = host.holdNextReply("get_commit_detail");
			const last = host.holdNextReply("get_commit_detail");
			seedCommit("second");
			await pressNavigationKey(key);
			await second.entered;

			seedCommit(end);
			await pressNavigationKey(key);
			const requested = await last.entered;

			expect(requested).toMatchObject({ oid: end });
			last.release(detailFor(end));
			await screen.findByText(`${end}.txt`);
			second.release(detailFor("second"));
			await drainReplies();
			expect(screen.getByTestId("commit-detail")).toHaveTextContent(
				`${end} change`,
			);
			expect(commitRow(end)).toHaveAttribute("aria-selected", "true");
		},
	);

	it("cancels an unfinished step when navigation returns to the displayed commit", async () => {
		await openRepository();
		await selectCommit("first");
		await within(await screen.findByTestId("commit-detail")).findByText("+17");
		const detail = host.holdNextReply("get_commit_detail");
		const statistics = host.holdNextReply("commit_stat");
		seedCommit("second");
		await pressNavigationKey("j");
		await detail.entered;

		await pressNavigationKey("k");
		detail.release(detailFor("second"));
		statistics.release({ files_changed: 1, insertions: 23, deletions: 2 });
		await drainReplies();

		expect(screen.getByTestId("commit-detail")).toHaveTextContent(
			"first change",
		);
		expect(commitRow("first")).toHaveAttribute("aria-selected", "true");
		expect(
			within(screen.getByTestId("commit-detail")).getByText("+17"),
		).toBeVisible();
	});

	it("finishes the displayed commit's statistics after a pending step is cancelled", async () => {
		const statistics = host.holdNextReply("commit_stat");
		await openRepository();
		await selectCommit("first");
		await screen.findByText("first.txt");
		const detail = host.holdNextReply("get_commit_detail");
		seedCommit("second");
		await pressNavigationKey("j");
		await detail.entered;
		await pressNavigationKey("k");

		statistics.release({ files_changed: 1, insertions: 17, deletions: 2 });
		await drainReplies();

		expect(
			within(screen.getByTestId("commit-detail")).getByText("+17"),
		).toBeVisible();
	});

	it("keeps details closed after an unfinished selection completes", async () => {
		await openRepository();
		await selectCommit("first");
		await screen.findByText("first.txt");
		const detail = host.holdNextReply("get_commit_detail");
		await selectCommit("second");
		await detail.entered;

		await fireEvent.click(
			screen.getByRole("button", { name: "Close commit detail" }),
		);
		detail.release(detailFor("second"));
		await drainReplies();

		expect(screen.queryByTestId("commit-detail")).toBeNull();
		expect(commitRow("first")).toHaveAttribute("aria-selected", "false");
		expect(commitRow("second")).toHaveAttribute("aria-selected", "false");
	});

	it("keeps a pending target selected when that row is clicked again", async () => {
		await openRepository();
		await selectCommit("first");
		await screen.findByText("first.txt");
		const detail = host.holdNextReply("get_commit_detail");
		await selectCommit("second");
		await detail.entered;

		await clickCommit("second");
		detail.release(detailFor("second"));
		await drainReplies();

		expect(screen.getByTestId("commit-detail")).toHaveTextContent(
			"second change",
		);
		expect(commitRow("second")).toHaveAttribute("aria-selected", "true");
	});

	it("returns to the uncommitted changes when their row is clicked", async () => {
		host.seedResponse("get_dirty_counts", {
			staged: 1,
			unstaged: 0,
			conflicted: 0,
		});
		await openRepository();
		const uncommittedChanges = (await screen.findByText("// WIP")).closest(
			'[data-testid="commit-row"]',
		) as HTMLElement;
		await selectCommit("first");
		await screen.findByText("first.txt");

		await fireEvent.click(uncommittedChanges);
		await drainReplies();

		expect(screen.queryByTestId("commit-detail")).toBeNull();
		expect(commitRow("first")).toHaveAttribute("aria-selected", "false");
	});

	describe("the uncommitted changes' message", () => {
		const DRAFT = "fix: draft";

		beforeEach(() => {
			host.seedResponse("get_dirty_counts", {
				staged: 1,
				unstaged: 0,
				conflicted: 0,
			});
		});

		function draftSummary(): HTMLInputElement {
			return screen.getByTestId("commit-form-subject") as HTMLInputElement;
		}

		async function typeDraftSummary(text: string): Promise<void> {
			await screen.findByTestId("commit-form-subject");
			await fireEvent.input(draftSummary(), { target: { value: text } });
		}

		function wipMessage(): Promise<HTMLElement> {
			return screen.findByRole("button", { name: /edit commit summary/ });
		}

		async function clickWipMessage(): Promise<void> {
			await fireEvent.click(await wipMessage());
			await drainReplies();
		}

		it("focuses the draft's summary from a selected commit", async () => {
			await openRepository();
			await typeDraftSummary(DRAFT);
			await selectCommit("first");
			await screen.findByText("first.txt");

			await clickWipMessage();

			expect(document.activeElement).toBe(draftSummary());
			expect(draftSummary().value).toBe(DRAFT);
		});

		it("opens the collapsed detail pane before focusing the draft's summary", async () => {
			const view = await openRepository({ rightPaneCollapsed: true });
			const inertAtFocus: boolean[] = [];
			draftSummary().addEventListener("focus", (e) => {
				const field = e.target as HTMLElement;
				inertAtFocus.push(
					[...ancestorsOf(field)].some((node) => node.inert === true),
				);
			});

			await clickWipMessage();

			expect(view.rightPaneChanges).toEqual([false]);
			expect(inertAtFocus).toEqual([false]);
			expect(document.activeElement).toBe(draftSummary());
		});

		it("shows its pencil while the draft's summary has the focus", async () => {
			await openRepository();

			await clickWipMessage();

			expect(screen.getByTestId("wip-edit-mark")).toHaveClass("text-accent");
		});

		it("keeps an amend being written across a look at a commit", async () => {
			host.seedResponse("get_head_commit_message", {
				oid: "head-oid",
				subject: "feat: as committed",
				body: null,
			});
			await openRepository();
			const uncommittedChanges = (await screen.findByText("// WIP")).closest(
				'[data-testid="commit-row"]',
			) as HTMLElement;
			await fireEvent.click(await screen.findByRole("tab", { name: "Amend" }));
			await drainReplies();
			await fireEvent.input(draftSummary(), {
				target: { value: "feat: as amended" },
			});
			await selectCommit("first");
			await screen.findByText("first.txt");

			await fireEvent.click(uncommittedChanges);
			await drainReplies();

			expect(screen.getByRole("tab", { name: "Amend" })).toHaveAttribute(
				"aria-selected",
				"true",
			);
			expect(draftSummary().value).toBe("feat: as amended");
		});

		it("saves the draft typed just before the view closes", async () => {
			const view = await openRepository();
			await typeDraftSummary("feat: last words");

			view.unmount();
			await drainReplies();

			expect(await getCommitDraft("/repo")).toEqual({
				subject: "feat: last words",
				body: "",
			});
		});

		it("saves no draft cleared just before the view closes", async () => {
			const view = await openRepository();
			await typeDraftSummary("feat: changed my mind");
			await typeDraftSummary("");

			view.unmount();
			await drainReplies();

			expect(await getCommitDraft("/repo")).toBeNull();
		});

		it("reads the draft's summary as it is typed", async () => {
			await openRepository();

			await typeDraftSummary("feat: live label");

			expect(await wipMessage()).toHaveTextContent("feat: live label");
		});
	});

	describe("on Escape", () => {
		it("deselects the selected commit", async () => {
			await openRepository();
			await selectCommit("first");
			await screen.findByText("first.txt");

			await fireEvent.keyDown(window, { key: "Escape" });
			await drainReplies();

			expect(screen.queryByTestId("commit-detail")).toBeNull();
			expect(commitRow("first")).toHaveAttribute("aria-selected", "false");
		});

		it("closes the commit's open file and keeps the commit selected", async () => {
			await openRepository();
			await selectCommit("first");
			await fireEvent.click(await screen.findByText("first.txt"));
			await screen.findByText("first file content");

			await fireEvent.keyDown(window, { key: "Escape" });
			await drainReplies();

			expect(screen.queryByText("first file content")).toBeNull();
			expect(commitRow("first")).toHaveAttribute("aria-selected", "true");
		});

		it("leaves the selected commit to a text field that has focus", async () => {
			seedBranch();
			await openRepository();
			await selectCommit("first");
			await screen.findByText("first.txt");
			await fireEvent.click(
				await screen.findByRole("button", { name: "Create new branch" }),
			);
			const branchName = await screen.findByPlaceholderText("New branch name");
			branchName.focus();

			await fireEvent.keyDown(branchName, { key: "Escape" });
			await drainReplies();

			expect(commitRow("first")).toHaveAttribute("aria-selected", "true");
		});

		it("keeps a conflict resolution being typed in the merge editor", async () => {
			host.seedResponse("get_status", {
				unstaged: [],
				staged: [],
				conflicted: [
					{ path: "README.md", status: "Conflicted", is_binary: false },
				],
			});
			host.seedResponse("get_merge_sides", makeMergeSides());
			await openRepository();
			await fireEvent.click(await screen.findByText("README.md"));
			await vi.dynamicImportSettled();
			const output = await screen.findByRole("textbox", {
				name: "Merge output",
			});
			output.focus();
			await fireEvent.input(output, { target: { value: "resolved\n" } });

			await fireEvent.keyDown(output, { key: "Escape" });
			await drainReplies();

			expect(screen.getByRole("textbox", { name: "Merge output" })).toHaveValue(
				"resolved\n",
			);
		});
	});

	it("scrolls to a parent whose link is clicked again while it loads", async () => {
		const view = await openRepository();
		seedCommit("first");
		host.seedResponse("get_commit_detail", {
			...detailFor("first"),
			parent_oids: ["second"],
		});
		await clickCommit("first");
		const parentLink = await screen.findByTitle(/^Go to parent second/);
		const scrolls = recordGraphScrolls(view.container);
		const detail = host.holdNextReply("get_commit_detail");
		seedCommit("second");
		await fireEvent.click(parentLink);
		await detail.entered;

		await fireEvent.click(parentLink);
		detail.release(detailFor("second"));
		await drainReplies();

		expect(scrolls).not.toEqual([]);
		expect(commitRow("second")).toHaveAttribute("aria-selected", "true");
	});

	it("reads a pending commit once when its row is clicked again", async () => {
		await openRepository();
		const detail = host.holdNextReply("get_commit_detail");
		await selectCommit("second");
		await detail.entered;

		await clickCommit("second");
		detail.release(detailFor("second"));
		await drainReplies();

		expect(
			host.requests.filter((request) => request.cmd === "get_commit_detail"),
		).toHaveLength(1);
	});

	it("keeps the selected commit when its row is clicked again", async () => {
		await openRepository();
		await selectCommit("first");
		await screen.findByText("first.txt");

		await clickCommit("first");
		await drainReplies();

		expect(screen.getByTestId("commit-detail")).toHaveTextContent(
			"first change",
		);
		expect(commitRow("first")).toHaveAttribute("aria-selected", "true");
	});

	it("opens a collapsed right pane when the selected commit is clicked again", async () => {
		const collapses: boolean[] = [];
		const view = await openRepository();
		await selectCommit("first");
		await screen.findByText("first.txt");
		await view.rerender({
			rightPaneCollapsed: true,
			onrightpanecollapsedchange: (collapsed: boolean) =>
				collapses.push(collapsed),
		});

		await clickCommit("first");
		await drainReplies();

		expect(collapses).toEqual([false]);
	});

	it("advances through commit diffs with j while metadata is pending", async () => {
		await openRepository();
		await selectCommit("first");
		await fireEvent.click(await screen.findByText("first.txt"));
		await screen.findByText("first file content");
		const second = host.holdNextReply("get_commit_detail");
		const third = host.holdNextReply("get_commit_detail");
		seedCommit("second");
		await fireEvent.keyDown(window, { key: "j" });
		await second.entered;

		seedCommit("third");
		await fireEvent.keyDown(window, { key: "j" });
		expect(await third.entered).toMatchObject({ oid: "third" });
		third.release(detailFor("third"));
		await screen.findByText("third file content");
		second.release(detailFor("second"));
		await drainReplies();

		expect(screen.getByText("third file content")).toBeVisible();
		expect(screen.queryByText("second file content")).toBeNull();
	});

	it("keeps the newest selection when an earlier statistic arrives last", async () => {
		const earlierStatistics = host.holdNextReply("commit_stat");
		await openRepository();
		await selectCommit("first");
		await screen.findByText("first.txt");
		await selectCommit("second");
		await within(await screen.findByTestId("commit-detail")).findByText("+23");

		earlierStatistics.release({
			files_changed: 1,
			insertions: 17,
			deletions: 2,
		});
		await drainReplies();

		const detail = screen.getByTestId("commit-detail");
		expect(detail).toHaveTextContent("second change");
		expect(within(detail).getByText("+23")).toBeVisible();
		expect(within(detail).queryByText("+17")).toBeNull();
	});

	it("keeps a deselected commit closed when its statistics arrive", async () => {
		const statistics = host.holdNextReply("commit_stat");
		await openRepository();
		await selectCommit("first");
		await screen.findByText("first.txt");

		await fireEvent.click(
			screen.getByRole("button", { name: "Close commit detail" }),
		);
		statistics.release({ files_changed: 1, insertions: 17, deletions: 2 });
		await drainReplies();

		expect(screen.queryByTestId("commit-detail")).toBeNull();
		expect(screen.queryByText("first.txt")).toBeNull();
	});

	it("uses immutable statistics when their commit is selected again", async () => {
		const earlier = host.holdNextReply("commit_stat");
		await openRepository();
		await selectCommit("first");
		await screen.findByText("first.txt");
		await fireEvent.click(
			screen.getByRole("button", { name: "Close commit detail" }),
		);
		host.holdNextReply("commit_stat");
		await selectCommit("first");
		await screen.findByText("first.txt");

		earlier.release({ files_changed: 1, insertions: 17, deletions: 2 });
		await drainReplies();

		expect(
			within(screen.getByTestId("commit-detail")).getByText("+17"),
		).toBeVisible();
	});

	it("keeps valid statistics when an earlier read for the same commit fails", async () => {
		const earlier = host.holdNextReply("commit_stat");
		await openRepository();
		await selectCommit("first");
		await screen.findByText("first.txt");
		await fireEvent.click(
			screen.getByRole("button", { name: "Close commit detail" }),
		);
		await selectCommit("first");
		await within(await screen.findByTestId("commit-detail")).findByText("+17");

		earlier.reject({ code: "git_error", message: "statistics unavailable" });
		await drainReplies();

		expect(
			within(screen.getByTestId("commit-detail")).getByText("+17"),
		).toBeVisible();
	});

	describe("when a read fails", () => {
		it.each(["get_commit_detail", "list_commit_files"])(
			"reports a current $0 failure",
			async (command) => {
				await openRepository();
				const read = host.holdNextReply(command);
				await selectCommit("first");
				await read.entered;

				read.reject({ code: "git_error", message: "commit data unavailable" });
				await drainReplies();

				expect(toasts.items).toContainEqual(
					expect.objectContaining({
						kind: "error",
						message: "commit data unavailable",
					}),
				);
				expect(screen.queryByTestId("commit-detail")).toBeNull();
			},
		);

		it("ignores an obsolete metadata failure after a newer commit is usable", async () => {
			await openRepository();
			const read = host.holdNextReply("get_commit_detail");
			await selectCommit("first");
			await read.entered;
			await selectCommit("second");
			await screen.findByText("second.txt");

			read.reject({
				code: "git_error",
				message: "old commit data unavailable",
			});
			await drainReplies();

			expect(toasts.items).toEqual([]);
			expect(screen.getByTestId("commit-detail")).toHaveTextContent(
				"second change",
			);
		});

		it("retains usable files and details after statistics fail", async () => {
			const statistics = host.holdNextReply("commit_stat");
			await openRepository();
			await selectCommit("first");
			await screen.findByText("first.txt");

			statistics.reject({
				code: "git_error",
				message: "statistics unavailable",
			});
			await drainReplies();

			expect(screen.getByText("first.txt")).toBeVisible();
			expect(screen.getByTestId("commit-detail")).toHaveTextContent(
				"first change",
			);
			expect(toasts.items).toEqual([]);
		});

		it("does not resurrect failed details when statistics arrive later", async () => {
			const files = host.holdNextReply("list_commit_files");
			const statistics = host.holdNextReply("commit_stat");
			await openRepository();
			await selectCommit("first");
			await files.entered;
			await statistics.entered;

			files.reject({ code: "git_error", message: "file list unavailable" });
			await drainReplies();
			statistics.release({ files_changed: 1, insertions: 17, deletions: 2 });
			await drainReplies();

			expect(screen.queryByTestId("commit-detail")).toBeNull();
			expect(screen.queryByText("first.txt")).toBeNull();
		});
	});
});

describe("interactive rebase preview", () => {
	async function openEditor() {
		const head = makeCommit({
			oid: "first",
			summary: "first change",
			is_head: true,
			in_head_chain: true,
			refs: [makeRef({ short_name: "main", is_head: true })],
		});
		const older = makeCommit({
			oid: "second",
			summary: "second change",
			in_head_chain: true,
		});
		host.seedResponse("get_rebase_todo", {
			source: { ref_name: "refs/heads/main", tip_oid: head.oid },
			base_oid: "parent",
			base_branch: null,
			items: [older, head],
		});
		seedCommit(head.oid);
		await openRepository({ commits: [head, older] });
		await fireEvent.contextMenu(commitRow(older.oid));
		await waitFor(() => {
			expect(host.contextMenu.items()).toContainEqual({
				label: "Interactive Rebase...",
				enabled: true,
			});
		});
		host.contextMenu.choose("Interactive Rebase...");
		return screen.findByRole("listbox", { name: "Commits to rebase" });
	}

	it("shows rebase files before totals and ignores a late count from the previous focus", async () => {
		const first = host.holdNextReply("commit_stat");
		const plan = await openEditor();
		await screen.findByText("first.txt");

		seedCommit("second");
		await fireEvent.click(within(plan).getByText("second change"));
		await screen.findByText("second.txt");
		await screen.findByText("+23");
		first.release({ files_changed: 1, insertions: 17, deletions: 2 });
		await drainReplies();

		expect(screen.getByText("+23")).toBeVisible();
		expect(screen.queryByText("+17")).toBeNull();
	});
});

async function openRepository(
	options: {
		rightPaneCollapsed?: boolean;
		repoPath?: string;
		commits?: GraphCommit[];
	} = {},
) {
	const rightPaneChanges: boolean[] = [];
	const scheduler = new FakeScheduler();
	const connections = new MachineConnections(scheduler, async () => {});
	host.seedGraph({
		commits: options.commits ?? [
			makeCommit({ oid: "first", summary: "first change" }),
			makeCommit({ oid: "second", summary: "second change" }),
			makeCommit({ oid: "third", summary: "third change" }),
			makeCommit({ oid: "fourth", summary: "fourth change" }),
		],
		max_columns: 1,
		checked: true,
		revision: 1,
	});
	const view = render(RepoView, {
		props: {
			repoPath: options.repoPath ?? "/repo",
			diffPreferences: DiffPreferences.defaults(),
			remoteState: createRemoteState(),
			leftPaneWidth: 200,
			leftPaneCollapsed: false,
			rightPaneWidth: 300,
			rightPaneCollapsed: options.rightPaneCollapsed ?? false,
			tabActive: true,
			windowFocused: false,
			reviewActive: false,
			contentMode: "hunk",
			oncontentmodechange: () => {},
			onreviewpanelshowingchange: () => {},
			onleftpanecollapsedchange: () => {},
			onrightpanecollapsedchange: (collapsed) => {
				rightPaneChanges.push(collapsed);
				void view.rerender({ rightPaneCollapsed: collapsed });
			},
			onleftpanewidthchange: () => {},
			onrightpanewidthchange: () => {},
			onleavereview: () => {},
		},
		context: new Map<symbol, unknown>([
			[SCHEDULER, scheduler],
			[MACHINE_CONNECTIONS, connections],
		]),
	});

	await screen.findAllByTestId("commit-row");
	return { ...view, rightPaneChanges, scheduler, connections };
}

function seedBranch(): void {
	host.seedResponse("list_refs", {
		local: [
			{
				name: "topic",
				is_head: false,
				upstream: null,
				ahead: 0,
				behind: 0,
				last_commit_timestamp: 0,
				remote: null,
			},
		],
		remote: [],
		tags: [],
		stashes: [],
	});
	host.seedResponse("resolve_ref", "first");
}

async function startSearch(query: string): Promise<void> {
	await host.emit("search-toggle", null);
	const search = await screen.findByPlaceholderText("Search commits…");
	vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
	await fireEvent.input(search, { target: { value: query } });
	await vi.advanceTimersByTimeAsync(200);
	vi.useRealTimers();
}

function recordGraphScrolls(container: HTMLElement): number[] {
	const viewport = container.querySelector<HTMLElement>(
		".virtual-list-viewport",
	);
	if (!viewport) throw new Error("commit graph viewport is not shown");

	const scrolls: number[] = [];
	viewport.scrollTo = (options?: ScrollToOptions | number) => {
		if (typeof options !== "number") scrolls.push(options?.top ?? 0);
	};

	return scrolls;
}

function detailFor(oid: string): CommitDetail {
	return {
		...makeCommit({ oid, summary: `${oid} change` }),
		message: `${oid} change`,
		committer_name: "Test",
		committer_email: "test@example.invalid",
		committer_timestamp: 0,
	};
}

/** Selects the commit and opens the one file it changes in the diff pane. */
async function openFileOf(oid: string): Promise<void> {
	await selectCommit(oid);
	await fireEvent.click(await screen.findByText(`${oid}.txt`));
	await screen.findByText(`${oid} file content`);
}

async function selectCommit(oid: string): Promise<void> {
	seedCommit(oid);
	await clickCommit(oid);
}

function seedCommit(oid: string): void {
	const file: FileDiff = {
		path: `${oid}.txt`,
		old_path: null,
		status: "Modified",
		is_binary: false,
		old_size: null,
		new_size: null,
		old_id: null,
		new_id: null,
		hunks: [],
	};
	host.seedResponse("get_commit_detail", detailFor(oid));
	host.seedResponse("list_commit_files", [file]);
	host.seedResponse("diff_commit_file", [fileDiff(oid)]);
	host.seedResponse("commit_stat", {
		files_changed: 1,
		insertions: oid === "first" ? 17 : 23,
		deletions: 2,
	});
}

function fileDiff(oid: string): FileDiff {
	return {
		path: `${oid}.txt`,
		old_path: null,
		status: "Modified",
		is_binary: false,
		old_size: null,
		new_size: null,
		old_id: null,
		new_id: null,
		hunks: [
			{
				header: "@@ -0,0 +1,1 @@",
				fingerprint: "edit",
				old_start: 0,
				old_lines: 0,
				new_start: 1,
				new_lines: 1,
				lines: [
					{
						origin: "Add",
						content: `${oid} file content`,
						old_lineno: null,
						new_lineno: 1,
						spans: [],
					},
				],
			},
		],
	};
}

function seedComparison(files: FileDiff[] = []): void {
	host.seedResponse("list_compare_files", files);
	host.seedResponse("compare_stat", {
		files_changed: 0,
		insertions: 0,
		deletions: 0,
	});
}

function hunkless(name: string): FileDiff {
	return { ...fileDiff(name), hunks: [] };
}

function loadedFile(name: string, content: string): FileDiff {
	const file = fileDiff(name);
	file.hunks[0].lines[0].content = content;

	return file;
}

async function openComparisonFile(
	name: string,
	content: string,
): Promise<void> {
	host.seedResponse("diff_compare_file", [loadedFile(name, content)]);
	await fireEvent.click(screen.getByText(`${name}.txt`));
	await screen.findByText(content);
}

async function compareCommit(
	baseOid: string,
	targetOid: string,
	files: FileDiff[] = [],
): Promise<void> {
	seedComparison(files);
	const base = host.holdNextReply("get_commit_detail");
	const target = host.holdNextReply("get_commit_detail");
	await fireEvent.click(commitRow(targetOid), { metaKey: true });
	await base.entered;
	await target.entered;
	base.release(detailFor(baseOid));
	target.release(detailFor(targetOid));
	await within(await screen.findByTestId("compare-header")).findByText(
		`${targetOid} change`,
	);
}

async function clickCommit(oid: string): Promise<void> {
	await fireEvent.click(commitRow(oid));
}

function commitRow(oid: string): HTMLElement {
	const row = screen
		.getAllByTestId("commit-row")
		.find((candidate) => candidate.textContent?.includes(`${oid} change`));
	if (!row) throw new Error(`commit row ${oid} is not shown`);

	return row;
}

/** Every status the page comes to show from here on, in the order shown. */
function recordStatuses(): string[] {
	const said: string[] = [];
	const observer = new MutationObserver(() => {
		for (const status of screen.queryAllByRole("status")) {
			const text = status.textContent?.trim() ?? "";
			if (said.at(-1) !== text) said.push(text);
		}
	});
	observer.observe(document.body, { subtree: true, childList: true });
	onTestFinished(() => observer.disconnect());

	return said;
}

async function pressNavigationKey(key: string): Promise<void> {
	const graph = commitRow("first").closest('[role="listbox"]');
	if (!graph) throw new Error("commit graph is not shown");

	await fireEvent.keyDown(graph, { key });
}

function* ancestorsOf(node: HTMLElement): Generator<HTMLElement> {
	for (let at = node.parentElement; at; at = at.parentElement) yield at;
}

async function drainReplies(): Promise<void> {
	await setImmediate();
	await tick();
}
