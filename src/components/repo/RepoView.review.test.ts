import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { findAllByTooltip } from "../../__tests__/helpers/by-tooltip.js";
import { loseDelta } from "../../__tests__/helpers/lost-mac.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { jumpToReviewLine } from "../../__tests__/helpers/repo/jump-to-review-line.js";
import {
	clickCommit,
	commitRow,
	detailFor,
	fileDiff,
	listed,
	type OpenedRepository,
	RepoViewHost,
} from "../../__tests__/helpers/repo-view-host.js";
import { aReviewCommit } from "../../__tests__/helpers/review-commit-fixture.js";
import { aReview } from "../../__tests__/helpers/review-fixture.js";
import { aReviewId, aThreadId } from "../../__tests__/helpers/review-ids.js";
import {
	reviewsRead,
	type StoredReview,
	StoredReviews,
} from "../../__tests__/helpers/stored-reviews.js";
import { ThreadBuilder } from "../../__tests__/helpers/thread-builder.js";
import { toasts } from "../../lib/toast.svelte.js";
import RepoView from "./RepoView.svelte";

const REVIEW: StoredReview = {
	review: aReview({ thread_count: 3, unresolved_count: 3 }),
	threads: [
		new ThreadBuilder({ id: aThreadId("first") })
			.onLines({ commit_oid: "first", file_path: "first.txt", start_line: 2 })
			.build(),
		new ThreadBuilder({ id: aThreadId("second"), text: "look here again" })
			.onLines({ commit_oid: "second", file_path: "second.txt", start_line: 1 })
			.build(),
		new ThreadBuilder({ id: aThreadId("pin") })
			.pinnedTo({ file_path: "current.txt", start_line: 3 })
			.build(),
	],
	commits: [aReviewCommit({ oid: "first" }), aReviewCommit({ oid: "second" })],
};
const ANOTHER: StoredReview = {
	review: aReview({ id: aReviewId("another"), title: "Another review" }),
	threads: [],
	commits: [],
};

let host: RepoViewHost;

beforeEach(() => {
	host = RepoViewHost.untilTestEnds();
});

describe(RepoView, () => {
	describe("review jumps", () => {
		let reviews: StoredReviews;

		beforeEach(() => {
			reviews = new StoredReviews(host);
			reviews.seed("/repo", REVIEW);
			host.seedResponse("open_current_file", fileDiff("current"));
			host.seedResponse("resolve_threads", []);
		});

		it("keeps the detail pane collapsed when a review jump opens the thread's code", async () => {
			const view = await host.openRepository({
				reviewActive: true,
				detailPaneCollapsed: true,
			});
			host.seedCommit("second");
			const read = host.holdNextReply("diff_commit_file");

			await jumpToReviewLine(1);
			await read.entered;
			read.release(fileDiff("second"));
			await vi.dynamicImportSettled();

			expect(await screen.findByText("second file content")).toBeVisible();
			expect(view.panes.detailPane.collapsed).toBe(true);
		});

		it("draws the author of a comment by the initials the repository signs with", async () => {
			host.seedResponse("get_user_name", "Ada Lovelace");

			await host.openRepository({ reviewActive: true });

			const authors = await findAllByTooltip(document.body, "You");
			expect(new Set(authors.map(({ textContent }) => textContent))).toEqual(
				new Set(["AL"]),
			);
		});

		it("opens the thread's file once its machine reconnects", async () => {
			const repoPath = "tailnet://delta/repo";
			reviews.seed(repoPath, REVIEW);
			const view = await host.openRepository({ repoPath });
			await view.setReviewing(true);
			host.seedCommit("second");
			const detail = host.holdNextReply("get_commit_detail");
			await jumpToReviewLine(1);
			await detail.entered;
			loseDelta(view.connections, { reason: null });
			detail.reject({ code: "connection_ended", message: "connection ended" });
			await repliesShown();

			view.connections.heard({
				machine: "delta",
				connected: true,
				reason: null,
				needs_a_change: false,
			});

			expect(await screen.findByText("second file content")).toBeVisible();
		});

		it.each([
			[
				"returning to the panel",
				(view: OpenedRepository) => view.pressReview(),
			],
			["leaving review", (view: OpenedRepository) => view.setReviewing(false)],
		] as const)(
			"keeps the previous file if a thread's commit answers after %s",
			async (_action, dismiss) => {
				const view = await host.openRepository();
				await host.openFileOf("third");
				await view.setReviewing(true);
				host.seedCommit("second");
				const detail = host.holdNextReply("get_commit_detail");
				await jumpToReviewLine(1);
				await detail.entered;

				await dismiss(view);
				detail.release(detailFor("second"));
				await repliesShown();
				await view.setReviewing(false);

				expect(screen.getByText("third file content")).toBeVisible();
				expect(commitRow("third")).toHaveAttribute("aria-selected", "true");
			},
		);

		it("keeps a newly shown review on screen when the old thread's commit answers", async () => {
			reviews.seed("/repo", REVIEW, ANOTHER);
			const view = await host.openRepository();
			await view.setReviewing(true);
			host.seedCommit("second");
			const detail = host.holdNextReply("get_commit_detail");
			await jumpToReviewLine(1);
			await detail.entered;

			await fireEvent.click(screen.getByLabelText("Show review another"));
			detail.release(detailFor("second"));
			await vi.dynamicImportSettled();
			await repliesShown();

			expect(host.count("diff_commit_file")).toBe(0);
			expect(
				screen.getByRole("region", { name: "Review threads" }),
			).toBeVisible();
			expect(screen.queryByText("second file content")).toBeNull();
		});

		it("reuses a pending commit read for a thread without loading the pager's file", async () => {
			const view = await host.openRepository();
			await host.openFileOf("third");
			host.seedCommit("second");
			host.seedResponse("list_commit_files", [
				listed("third"),
				listed("second"),
			]);
			const detail = host.holdNextReply("get_commit_detail");
			await clickCommit("second");
			await detail.entered;
			await view.setReviewing(true);

			await jumpToReviewLine(1);
			detail.release(detailFor("second"));

			expect(await screen.findByText("second file content")).toBeVisible();
			const requests = host.requests.filter(
				({ args }) => args.oid === "second",
			);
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
			const view = await host.openRepository();
			await host.openFileOf("first");
			host.seedCommit("second");
			host.seedResponse("list_commit_files", []);
			await clickCommit("second");
			await screen.findByText("This commit has no changes");
			await view.setReviewing(true);

			await jumpToReviewLine(3);

			expect(await screen.findByText("current file content")).toBeVisible();
		});

		it("closes a pin opened over a commit diff with one Escape", async () => {
			const view = await host.openRepository();
			await host.openFileOf("third");
			await view.setReviewing(true);
			await jumpToReviewLine(3);
			await screen.findByText("current file content");

			await fireEvent.keyDown(window, { key: "Escape" });

			expect(
				screen.getByRole("region", { name: "Review threads" }),
			).toBeVisible();
		});

		it("replaces a pinned file so one Escape closes the commit diff", async () => {
			const view = await host.openRepository();
			await view.setReviewing(true);
			await jumpToReviewLine(3);
			await screen.findByText("current file content");
			await view.pressReview();
			host.seedCommit("second");
			await jumpToReviewLine(1);
			await screen.findByText("second file content");

			await fireEvent.keyDown(window, { key: "Escape" });

			expect(
				screen.getByRole("region", { name: "Review threads" }),
			).toBeVisible();
		});

		it("keeps the graph selection when a commit header supersedes a pending thread", async () => {
			const view = await host.openRepository();
			await view.setReviewing(true);
			host.seedCommit("second");
			const detail = host.holdNextReply("get_commit_detail");
			await jumpToReviewLine(1);
			await detail.entered;
			host.seedCommit("first");

			await fireEvent.click(screen.getByLabelText("Jump to commit first"));
			detail.release(detailFor("second"));

			expect(await screen.findByTestId("commit-detail")).toHaveTextContent(
				"first change",
			);
		});

		it("keeps the newer thread's file when the earlier commit answers last", async () => {
			const view = await host.openRepository();
			await view.setReviewing(true);
			host.seedCommit("first");
			const earlier = host.holdNextReply("get_commit_detail");
			await jumpToReviewLine(2);
			await earlier.entered;
			host.seedCommit("second");
			await jumpToReviewLine(1);
			await screen.findByText("second file content");

			earlier.release(detailFor("first"));
			await repliesShown();

			expect(screen.getByTestId("diff-path")).toHaveAttribute(
				"data-path",
				"second.txt",
			);
			expect(screen.getByText("second file content")).toBeVisible();
		});

		it("keeps navigating from the open diff if the thread's commit cannot load", async () => {
			const view = await host.openRepository();
			await host.openFileOf("third");
			await view.setReviewing(true);
			host.seedCommit("second");
			const detail = host.holdNextReply("get_commit_detail");
			await jumpToReviewLine(1);
			await detail.entered;

			detail.reject({ code: "git_error", message: "commit unavailable" });
			await repliesShown();

			expect(screen.getByText("third file content")).toBeVisible();
			await view.setReviewing(false);
			await host.selectCommit("first");
			expect(await screen.findByText("first file content")).toBeVisible();
		});

		it("reads only the thread's file when jumping from a different diff", async () => {
			const view = await host.openRepository();
			await host.openFileOf("third");
			await view.setReviewing(true);
			host.seedCommit("second");
			host.seedResponse("list_commit_files", [
				listed("third"),
				listed("second"),
			]);

			await jumpToReviewLine(1);
			await screen.findByText("second file content");

			const reads = host.requests.filter(
				({ cmd, args }) => cmd === "diff_commit_file" && args.oid === "second",
			);
			expect(reads.map(({ args }) => args.filePath)).toEqual(["second.txt"]);
		});

		it("shows the thread when the rewritten commit no longer changes its file", async () => {
			const view = await host.openRepository();
			await view.setReviewing(true);
			host.seedCommit("second");
			host.seedResponse("list_commit_files", [listed("other")]);
			const diff = host.holdNextReply("diff_commit_file");
			await jumpToReviewLine(1);
			await diff.entered;
			await screen.findByText("Loading diff…");

			diff.release(null);
			await repliesShown();

			expect(
				screen.getByRole("region", { name: "No changes to show" }),
			).toBeVisible();
			expect(screen.getByRole("article")).toHaveTextContent("look here again");
		});
	});

	describe("review file finder", () => {
		it("preserves the query through startup review hydration", async () => {
			const restored = aReview({ title: "Restored review" });
			const other = aReview({
				id: aReviewId("OTHER001"),
				title: "Other review",
			});
			const held = [restored, other].map((review) => ({
				review,
				threads: [],
				commits: [],
			}));
			new StoredReviews(host).seed("/repo", ...held);
			const initialReview = host.holdNextReply("read_reviews");
			const view = await host.openRepository();
			await initialReview.entered;
			await view.setReviewing(true);
			const files = host.holdNextReply("list_tracked_files");
			await fireEvent.click(await screen.findByText(/Comment on a File/));
			await files.entered;
			const input = screen.getByRole("combobox", {
				name: /Find a tracked file/,
			});
			await fireEvent.input(input, { target: { value: "second" } });

			initialReview.release(reviewsRead(held));
			await repliesShown();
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
			const view = await host.openRepository();
			await view.setReviewing(true);
			const files = host.holdNextReply("list_tracked_files");
			await fireEvent.click(await screen.findByText(/Comment on a File/));
			await files.entered;

			const input = screen.getByRole("combobox", {
				name: /Find a tracked file/,
			});
			expect(input).toHaveFocus();
			await fireEvent.input(input, { target: { value: "second" } });
			await fireEvent.keyDown(input, { key: "ArrowDown" });
			files.release([
				{ path: "first.txt", changed: false },
				{ path: "second.txt", changed: false },
			]);

			expect(
				await screen.findByRole("option", {
					name: "second.txt",
					selected: true,
				}),
			).toBeVisible();
			expect(screen.queryByRole("option", { name: "first.txt" })).toBeNull();
			expect(input).toHaveFocus();
		});

		it("keeps a dismissed finder closed when an older listing fails", async () => {
			const view = await host.openRepository();
			await view.setReviewing(true);
			const files = host.holdNextReply("list_tracked_files");
			await fireEvent.click(await screen.findByText(/Comment on a File/));
			await files.entered;

			await fireEvent.keyDown(
				screen.getByRole("combobox", { name: /Find a tracked file/ }),
				{ key: "Escape" },
			);
			files.reject({ code: "not_open", message: "Repository not open: trunk" });
			await repliesShown();

			expect(
				screen.queryByRole("dialog", { name: "Comment on a File" }),
			).toBeNull();
			expect(toasts.items).toEqual([]);
		});

		it("drops an older listing when leaving and returning to the review tab", async () => {
			const view = await host.openRepository();
			await view.setReviewing(true);
			const older = host.holdNextReply("list_tracked_files");
			await fireEvent.click(await screen.findByText(/Comment on a File/));
			await older.entered;

			view.windowReview.press();
			await view.rerender({ tabActive: false });
			view.windowReview.press();
			await view.rerender({ tabActive: true });
			host.seedResponse("list_tracked_files", [
				{ path: "current.txt", changed: false },
			]);
			await fireEvent.click(await screen.findByText(/Comment on a File/));
			const input = screen.getByRole("combobox", {
				name: /Find a tracked file/,
			});
			await screen.findByRole("option", { name: "current.txt" });
			older.release([{ path: "stale.txt", changed: false }]);
			await repliesShown();

			expect(screen.queryByRole("option", { name: "stale.txt" })).toBeNull();
			expect(screen.getByRole("option", { name: "current.txt" })).toBeVisible();
			expect(input).toHaveFocus();
		});
	});
});
