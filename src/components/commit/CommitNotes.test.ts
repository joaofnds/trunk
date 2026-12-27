import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	NOTED_COMMIT,
	ShownCommitNotes,
} from "../../__tests__/helpers/commit/shown-commit-notes.js";
import { CommitReviewBuilder } from "../../__tests__/helpers/commit-review-builder.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { aReview } from "../../__tests__/helpers/review-fixture.js";
import { aReviewId, aThreadId } from "../../__tests__/helpers/review-ids.js";
import { errorsShown } from "../../__tests__/helpers/shown-toasts.js";
import { ThreadBuilder } from "../../__tests__/helpers/thread-builder.js";
import {
	pressEscapeIn,
	sendWithKeys,
} from "../../__tests__/helpers/write-in.js";
import CommitNotes from "./CommitNotes.svelte";

const NOTE = new ThreadBuilder({ commit_oid: NOTED_COMMIT });

describe(CommitNotes, () => {
	let host: RepositoryReadHost;

	beforeEach(() => {
		host = RepositoryReadHost.untilTestEnds();
		host.accepts("add_commit_thread");
	});

	it("heads the list with no count while the commit has no note", () => {
		ShownCommitNotes.show();

		expect(screen.getByText("Notes")).toBeInTheDocument();
	});

	it("shows the notes on its commit alone, and counts them", () => {
		ShownCommitNotes.show(
			new CommitReviewBuilder({
				comments: {
					activeReview: aReview(),
					threads: [
						NOTE.with({ id: aThreadId("note-1"), text: "first note" }).build(),
						NOTE.with({ id: aThreadId("note-2"), text: "second note" }).build(),
						NOTE.with({
							id: aThreadId("note-3"),
							text: "on another commit",
							commit_oid: "another",
						}).build(),
					],
				},
			}).build(),
		);

		expect(screen.getByText("first note")).toBeInTheDocument();
		expect(screen.getByText("second note")).toBeInTheDocument();
		expect(screen.queryByText("on another commit")).toBeNull();
		expect(screen.getByText("Notes(2)")).toBeInTheDocument();
	});

	it.each(["done", "dismissed"] as const)(
		"starts a %s note folded to its header",
		(state) => {
			ShownCommitNotes.show(
				new CommitReviewBuilder({
					comments: {
						activeReview: aReview(),
						threads: [NOTE.with({ state }).build()],
					},
				}).build(),
			);

			expect(
				screen.getByRole("button", { name: "Expand thread" }),
			).toHaveAttribute("aria-expanded", "false");
		},
	);

	it("draws Add note as a small ghost control", () => {
		ShownCommitNotes.show();

		expect(screen.getByRole("button", { name: "Add Note" })).toHaveClass(
			"h-control-sm",
			"hover:bg-hover",
		);
	});

	describe("a note being written", () => {
		it("is sent as it was written", async () => {
			const notes = ShownCommitNotes.show();
			await notes.write("  a new note  ");

			await press("Add Note");

			expect(host.sent("add_commit_thread")).toEqual([
				{
					path: "/repo",
					commitOid: NOTED_COMMIT,
					text: "  a new note  ",
					delivery: "send",
				},
			]);
		});

		it("is sent on Cmd-Enter", async () => {
			const notes = ShownCommitNotes.show();
			await notes.write("a new note");

			await sendWithKeys("Comment");

			expect(host.sent("add_commit_thread")).toMatchObject([
				{ text: "a new note", delivery: "send" },
			]);
		});

		it("is held in a new batch from Start a batch", async () => {
			const notes = ShownCommitNotes.show();
			await notes.write("a new note");

			await press("Start a Batch");

			expect(host.sent("add_commit_thread")).toMatchObject([
				{ text: "a new note", delivery: "hold" },
			]);
		});

		it("joins the batch its review holds", async () => {
			const notes = ShownCommitNotes.show(
				new CommitReviewBuilder({
					comments: {
						threads: [],
						activeReview: aReview({ pending_count: 1 }),
					},
				}).build(),
			);
			await notes.write("a new note");

			await press("Add to Batch");

			expect(host.sent("add_commit_thread")).toMatchObject([
				{ text: "a new note", delivery: "hold" },
			]);
		});

		it("names the review it lands in", async () => {
			const notes = ShownCommitNotes.show(
				new CommitReviewBuilder({
					comments: {
						threads: [],
						activeReview: aReview({
							id: aReviewId("REVIEW01"),
							title: "Lane colors",
						}),
					},
				}).build(),
			);

			await notes.write("a new note");

			expect(screen.getByText(/Lands in/)).toHaveTextContent(
				"Lands in REVIEW01 Lane colors",
			);
		});

		it("closes once it is saved", async () => {
			const notes = ShownCommitNotes.show();
			await notes.write("a new note");

			await press("Add Note");

			expect(notes.composer).toBeNull();
		});

		it("stays open and is not sent with nothing but spaces in it", async () => {
			const notes = ShownCommitNotes.show();
			await notes.write("   ");

			await press("Add Note");

			expect(host.sent("add_commit_thread")).toEqual([]);
			expect(notes.composer).toBeInTheDocument();
		});

		it("is kept when it is refused", async () => {
			host.refuses("add_commit_thread", {
				code: "archived",
				message: "review is published",
			});
			const notes = ShownCommitNotes.show();
			await notes.write("a new note");

			await press("Add Note");

			expect(errorsShown()).toEqual(["review is published"]);
			expect(notes.composer).toHaveValue("a new note");
		});

		it("is discarded on Cancel", async () => {
			const notes = ShownCommitNotes.show();
			await notes.write("abandoned");

			await press("Cancel");
			await press("Add Note");

			expect(notes.composer).toHaveValue("");
		});

		it("closes on Escape", async () => {
			const notes = ShownCommitNotes.show();
			await press("Add Note");

			await pressEscapeIn("Comment");

			expect(notes.composer).toBeNull();
		});
	});

	describe("while a note saves", () => {
		it("is sent once, however often Add note is pressed", async () => {
			host.holdNextReply("add_commit_thread");
			const notes = ShownCommitNotes.show();
			await notes.write("a new note");

			await press("Add Note");
			await press("Add Note");

			expect(host.count("add_commit_thread")).toBe(1);
		});

		it("holds the button that was pressed busy, and the other one disabled", async () => {
			host.holdNextReply("add_commit_thread");
			const notes = ShownCommitNotes.show();
			await notes.write("a new note");

			await press("Start a Batch");

			expect(
				screen.getByRole("button", { name: "Start a Batch" }),
			).toHaveAttribute("aria-busy", "true");
			expect(screen.getByRole("button", { name: "Add Note" })).toBeDisabled();
		});

		it("takes a note on another commit, which the first one's save leaves alone", async () => {
			const firstSave = host.holdNextReply("add_commit_thread");
			const notes = ShownCommitNotes.show();
			await notes.write("on the first commit");
			await press("Add Note");
			await notes.given({ commitOid: "another" });
			await notes.write("on the other commit");

			firstSave.release();
			await repliesShown();

			expect(notes.composer).toHaveValue("on the other commit");
		});

		it("sends a note on another commit", async () => {
			host.holdNextReply("add_commit_thread");
			const notes = ShownCommitNotes.show();
			await notes.write("on the first commit");
			await press("Add Note");
			await notes.given({ commitOid: "another" });
			await notes.write("on the other commit");

			await press("Add Note");

			expect(host.sent("add_commit_thread")).toMatchObject([
				{ commitOid: NOTED_COMMIT, text: "on the first commit" },
				{ commitOid: "another", text: "on the other commit" },
			]);
		});
	});

	describe("with every comment hidden", () => {
		const hidden = new CommitReviewBuilder({ filter: "none" }).build();

		it("shows nothing and offers no note", () => {
			const notes = ShownCommitNotes.show(hidden);

			expect(notes.region).not.toBeVisible();
			expect(notes.region).toHaveAttribute("aria-hidden", "true");
			expect(screen.queryByRole("button", { name: "Add Note" })).toBeNull();
		});

		it("hides the note being written", async () => {
			const notes = ShownCommitNotes.show();
			await notes.write("a new note");

			await notes.given({ review: { ...notes.review, filter: "none" } });

			expect(notes.region).not.toBeVisible();
			expect(notes.composer).toBeNull();
		});
	});

	it("comes back with the note being written in it", async () => {
		const first = ShownCommitNotes.show();
		await first.write("a retained note");
		first.unmount();

		const second = ShownCommitNotes.show(first.review);

		expect(second.composer).toHaveValue("a retained note");
	});
});
