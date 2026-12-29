import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { commentPills } from "../../__tests__/helpers/comment-pills.js";
import {
	reviewHolding,
	showNotes,
} from "../../__tests__/helpers/commit/noted-commit-detail.js";
import { CommitReviewBuilder } from "../../__tests__/helpers/commit-review-builder.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { aReplyId, aThreadId } from "../../__tests__/helpers/review-ids.js";
import {
	aCommitDetail,
	ShownCommitDetail,
} from "../../__tests__/helpers/shown-commit-detail.js";
import { ThreadBuilder } from "../../__tests__/helpers/thread-builder.js";
import { aReply } from "../../__tests__/helpers/thread-fixture.js";
import { sendWithKeys, writeIn } from "../../__tests__/helpers/write-in.js";
import CommitDetail from "./CommitDetail.svelte";

const { oid } = aCommitDetail();
const aNote = new ThreadBuilder({
	id: aThreadId("note-1"),
	text: "left on the whole commit",
	commit_oid: oid,
});
const note = aNote.build();
const answered = {
	...note,
	replies: [aReply({ id: aReplyId("reply-1"), text: "original" })],
};

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
});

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

		it("adds a note under the commit's whole id", async () => {
			await showNotes(host);
			await press("Add Note");
			await fireEvent.input(screen.getByRole("textbox", { name: "Comment" }), {
				target: { value: "on the whole commit" },
			});

			await press("Add Note");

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
			await showNotes(host, note);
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
			await showNotes(host, note);

			await press("Mark Done");

			expect(host.sent("set_thread_state")).toEqual([
				{ path: "/repo", id: "note-1", next: "done" },
			]);
		});

		it("edits a reply", async () => {
			await showNotes(host, answered);
			await press("Edit reply");
			await writeIn("Edit reply", "corrected");

			await press("Save");

			expect(host.sent("edit_reply")).toEqual([
				{ path: "/repo", id: "reply-1", text: "corrected" },
			]);
		});

		it("deletes a reply once the user agrees", async () => {
			host.dialog.confirms();
			await showNotes(host, answered);

			await press("Delete reply");

			expect(host.sent("delete_reply")).toEqual([
				{ path: "/repo", id: "reply-1" },
			]);
			expect(host.dialog.questions).toHaveLength(1);
		});
	});

	it("keeps a note folded for the return to its commit", async () => {
		const shown = await ShownCommitDetail.show({
			review: await reviewHolding(host, note),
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
			const finished = aNote
				.with({
					id: aThreadId("note-2"),
					text: "completed note",
					state: "done",
				})
				.build();
			const review = await reviewHolding(host, note, finished);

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
