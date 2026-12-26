import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { commentPills } from "../../__tests__/helpers/comment-pills.js";
import { CommitReviewBuilder } from "../../__tests__/helpers/commit-review-builder.js";
import { openReviewComments } from "../../__tests__/helpers/open-review-comments.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { aReview } from "../../__tests__/helpers/review-fixture.js";
import { aReplyId, aThreadId } from "../../__tests__/helpers/review-ids.js";
import {
	aCommitDetail,
	ShownCommitDetail,
} from "../../__tests__/helpers/shown-commit-detail.js";
import { StoredReviews } from "../../__tests__/helpers/stored-reviews.js";
import { ThreadBuilder } from "../../__tests__/helpers/thread-builder.js";
import { aReply } from "../../__tests__/helpers/thread-fixture.js";
import { sendWithKeys, writeIn } from "../../__tests__/helpers/write-in.js";
import type { Thread } from "../../lib/command-replies.js";
import CommitDetail from "./CommitDetail.svelte";

const { oid } = aCommitDetail();
const note = new ThreadBuilder({
	id: aThreadId("note-1"),
	text: "left on the whole commit",
	commit_oid: oid,
}).build();
const answered = {
	...note,
	replies: [aReply({ id: aReplyId("reply-1"), text: "original" })],
};

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
});

async function reviewHolding(...threads: readonly Thread[]) {
	new StoredReviews(host).seed("/repo", {
		review: aReview(),
		threads,
		commits: [],
	});
	const comments = openReviewComments();
	await repliesShown();

	return new CommitReviewBuilder({ comments }).build();
}

describe(CommitDetail, () => {
	describe("notes on the whole commit", () => {
		beforeEach(() => {
			host.accepts(
				"add_commit_thread",
				"add_reply",
				"edit_reply",
				"delete_reply",
				"set_thread_state",
			);
		});

		async function showNotes(...threads: readonly Thread[]) {
			await ShownCommitDetail.show({
				review: await reviewHolding(...threads),
			});
		}

		it("adds a note under the commit's whole id", async () => {
			await showNotes();
			await press("Add note");
			await fireEvent.input(
				screen.getByPlaceholderText("Leave a note on this commit…"),
				{ target: { value: "on the whole commit" } },
			);

			await press("Add note");

			expect(host.sent("add_commit_thread")).toEqual([
				{
					path: "/repo",
					commitOid: oid,
					text: "on the whole commit",
					delivery: "send",
				},
			]);
		});

		it("sends a reply to a note", async () => {
			await showNotes(note);
			await writeIn("Reply", "reply text");

			await sendWithKeys("Reply");

			expect(host.sent("add_reply")).toEqual([
				{
					path: "/repo",
					threadId: "note-1",
					text: "reply text",
					delivery: "send",
				},
			]);
		});

		it("marks a note done", async () => {
			await showNotes(note);

			await press("Mark done");

			expect(host.sent("set_thread_state")).toEqual([
				{ path: "/repo", id: "note-1", next: "done" },
			]);
		});

		it("edits a reply", async () => {
			await showNotes(answered);
			await press("Edit reply");
			await writeIn("Edit reply", "corrected");

			await press("Save");

			expect(host.sent("edit_reply")).toEqual([
				{ path: "/repo", id: "reply-1", text: "corrected" },
			]);
		});

		it("deletes a reply without asking first", async () => {
			await showNotes(answered);

			await press("Delete reply");

			expect(host.sent("delete_reply")).toEqual([
				{ path: "/repo", id: "reply-1" },
			]);
			expect(host.dialog.questions).toEqual([]);
		});
	});

	it("keeps a note folded for the return to its commit", async () => {
		const shown = await ShownCommitDetail.show({
			review: await reviewHolding(note),
		});
		await press("Collapse thread");
		await shown.given({ commitDetail: aCommitDetail({ oid: "def456" }) });

		await shown.given({ commitDetail: aCommitDetail() });

		expect(
			screen.getByRole("button", { name: "Expand thread" }),
		).toBeInTheDocument();
	});

	describe("filtering the review to finished threads", () => {
		const filter = { states: ["done"] as const, stale: true };

		it("hides the notes still open", async () => {
			const finished = {
				...note,
				id: aThreadId("note-2"),
				text: "completed note",
				state: "done",
			} as const;
			const review = await reviewHolding(note, finished);

			await ShownCommitDetail.show({ review: { ...review, filter } });

			expect(screen.getByText("completed note")).toBeVisible();
			expect(screen.getByText("left on the whole commit")).not.toBeVisible();
		});

		it("counts a file's finished threads in their tone", async () => {
			await ShownCommitDetail.show({
				review: new CommitReviewBuilder({
					filter,
					tallies: {
						byFile: new Map([[`${oid}\0src/main.ts`, { done: 2 }]]),
					},
				}).build(),
			});

			const badge = screen.getByLabelText("2 done review comments");

			expect(commentPills(badge)).toEqual(["2 done"]);
		});
	});
});
