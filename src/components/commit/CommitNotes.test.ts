import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import { tick } from "svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { clockContext } from "../../__tests__/helpers/clock-context.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { aReviewId, aThreadId } from "../../__tests__/helpers/review-ids.js";
import { freshCommitEditors } from "../../__tests__/helpers/review-props.js";
import { aThread } from "../../__tests__/helpers/thread-fixture.js";
import type { ReviewId } from "../../lib/command-replies.js";
import { ReviewEditorStore } from "../../lib/review/review-editors.svelte.js";
import { ALL_THREADS } from "../../lib/review/review-filter.js";
import { toasts } from "../../lib/toast.svelte.js";
import CommitNotes from "./CommitNotes.svelte";

const commitOid = "abc123def456";

function renderNotes(
	notes = [] as ReturnType<typeof aThread>[],
	overrides: Partial<ComponentProps<typeof CommitNotes>> = {},
) {
	return render(CommitNotes, {
		props: {
			reviewFilter: ALL_THREADS,
			notes,
			repoPath: "/repo",
			commitOid,
			activeReviewId: null,
			batchHeld: false,
			...freshCommitEditors(),
			...overrides,
		},
		context: clockContext(),
	});
}

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
	host.accepts("add_commit_thread");
});

describe("CommitNotes", () => {
	it("renders the notes heading with no count when the commit has no notes", () => {
		renderNotes();

		expect(screen.getByText("Notes")).toBeInTheDocument();
	});

	it("renders each note's text and counts them in the heading", () => {
		renderNotes([
			aThread({
				id: aThreadId("note-1"),
				text: "first note",
				commit_oid: commitOid,
			}),
			aThread({
				id: aThreadId("note-2"),
				text: "second note",
				commit_oid: commitOid,
			}),
		]);

		expect(screen.getByText("first note")).toBeInTheDocument();
		expect(screen.getByText("second note")).toBeInTheDocument();
		expect(screen.getByText("Notes(2)")).toBeInTheDocument();
	});

	it.each(["done", "dismissed"] as const)(
		"starts a %s note folded to its header",
		(state) => {
			renderNotes([
				aThread({
					id: aThreadId("note-1"),
					state,
					commit_oid: commitOid,
					allowed_transitions: ["open"],
				}),
			]);

			expect(
				screen.getByRole("button", { name: "Expand thread" }),
			).toHaveAttribute("aria-expanded", "false");
		},
	);

	it("draws Add note as a small ghost control", () => {
		renderNotes();

		expect(screen.getByText("Add note").closest("button")).toHaveClass(
			"h-control-sm",
			"hover:bg-hover",
		);
	});

	it("saves a composed note via add_commit_thread with the repo path and commit oid", async () => {
		renderNotes();

		await fireEvent.click(screen.getByText("Add note"));
		const textarea = screen.getByPlaceholderText(
			"Leave a note on this commit…",
		);
		await fireEvent.input(textarea, { target: { value: "  a new note  " } });
		await fireEvent.click(screen.getByRole("button", { name: "Add note" }));

		expect(host.sent("add_commit_thread")[0]).toEqual({
			path: "/repo",
			commitOid,
			text: "a new note",
			delivery: "send",
		});
	});

	it("holds a composed note in a new batch from Start a batch", async () => {
		renderNotes();
		await fireEvent.click(screen.getByText("Add note"));
		await fireEvent.input(
			screen.getByPlaceholderText("Leave a note on this commit…"),
			{ target: { value: "a new note" } },
		);

		await fireEvent.click(
			screen.getByRole("button", { name: "Start a batch" }),
		);

		expect(host.sent("add_commit_thread")[0]).toEqual({
			path: "/repo",
			commitOid,
			text: "a new note",
			delivery: "hold",
		});
	});

	it("holds Start a batch busy, not Add note, while a held note saves", async () => {
		host.holdNextReply("add_commit_thread");
		renderNotes();
		await fireEvent.click(screen.getByText("Add note"));
		await fireEvent.input(
			screen.getByPlaceholderText("Leave a note on this commit…"),
			{ target: { value: "a new note" } },
		);

		await fireEvent.click(
			screen.getByRole("button", { name: "Start a batch" }),
		);
		await tick();

		expect(
			screen.getByRole("button", { name: "Start a batch" }),
		).toHaveAttribute("aria-busy", "true");
		expect(screen.getByRole("button", { name: "Add note" })).toBeDisabled();
	});

	it("adds a composed note to the batch the review holds", async () => {
		renderNotes([], { batchHeld: true });
		await fireEvent.click(screen.getByText("Add note"));
		await fireEvent.input(
			screen.getByPlaceholderText("Leave a note on this commit…"),
			{ target: { value: "a new note" } },
		);

		await fireEvent.click(screen.getByRole("button", { name: "Add to batch" }));

		expect(host.sent("add_commit_thread")[0]).toEqual({
			path: "/repo",
			commitOid,
			text: "a new note",
			delivery: "hold",
		});
	});

	it("adds the composed note on Cmd-Enter", async () => {
		renderNotes();
		await fireEvent.click(screen.getByText("Add note"));
		const textarea = screen.getByPlaceholderText(
			"Leave a note on this commit…",
		);
		await fireEvent.input(textarea, { target: { value: "a new note" } });

		await fireEvent.keyDown(textarea, { key: "Enter", metaKey: true });

		expect(host.sent("add_commit_thread")[0]).toEqual({
			path: "/repo",
			commitOid,
			text: "a new note",
			delivery: "send",
		});
	});

	it("names the review the note lands in", async () => {
		renderNotes([], { activeReviewId: aReviewId("REVIEW01") });

		await fireEvent.click(screen.getByText("Add note"));

		expect(screen.getByText(/Lands in/)).toHaveTextContent("REVIEW01");
	});

	it("closes the composer once the note is saved", async () => {
		renderNotes();

		await fireEvent.click(screen.getByText("Add note"));
		const textarea = screen.getByPlaceholderText(
			"Leave a note on this commit…",
		);
		await fireEvent.input(textarea, { target: { value: "a new note" } });
		await fireEvent.click(screen.getByRole("button", { name: "Add note" }));

		await waitFor(() =>
			expect(
				screen.queryByPlaceholderText("Leave a note on this commit…"),
			).not.toBeInTheDocument(),
		);
	});

	it("keeps the composer open and saves nothing when the text is only whitespace", async () => {
		renderNotes();

		await fireEvent.click(screen.getByText("Add note"));
		const textarea = screen.getByPlaceholderText(
			"Leave a note on this commit…",
		);
		await fireEvent.input(textarea, { target: { value: "   " } });
		await fireEvent.click(screen.getByRole("button", { name: "Add note" }));

		expect(host.sent("add_commit_thread")).toEqual([]);
		expect(textarea).toBeInTheDocument();
	});

	it("saves once when Add note is clicked again while the first save is in flight", async () => {
		const save = host.holdNextReply("add_commit_thread");
		renderNotes();

		await fireEvent.click(screen.getByText("Add note"));
		await fireEvent.input(
			screen.getByPlaceholderText("Leave a note on this commit…"),
			{ target: { value: "a new note" } },
		);
		await fireEvent.click(screen.getByRole("button", { name: "Add note" }));
		await fireEvent.click(screen.getByRole("button", { name: "Add note" }));
		save.release(null);

		expect(host.count("add_commit_thread")).toBe(1);
	});

	it("adds a note to another commit while the first note saves", async () => {
		host.holdNextReply("add_commit_thread");
		const editors = new ReviewEditorStore();
		const editorDraftFor = (
			reviewId: ReviewId | null,
			{
				surface,
				target,
			}: { readonly surface: string; readonly target: string },
		) => editors.draft(reviewId, { surface, target });
		const view = renderNotes([], { editorDraftFor });
		await fireEvent.click(screen.getByText("Add note"));
		await fireEvent.input(
			screen.getByPlaceholderText("Leave a note on this commit…"),
			{ target: { value: "first note" } },
		);
		await fireEvent.click(screen.getByRole("button", { name: "Add note" }));

		await view.rerender({ commitOid: "different-commit" });
		await fireEvent.click(screen.getByText("Add note"));
		await fireEvent.input(
			screen.getByPlaceholderText("Leave a note on this commit…"),
			{ target: { value: "second note" } },
		);
		await fireEvent.click(screen.getByRole("button", { name: "Add note" }));

		expect(host.count("add_commit_thread")).toBe(2);
	});

	it("does not clear a replacement commit draft when the first save resolves", async () => {
		const firstSave = host.holdNextReply("add_commit_thread");
		const editors = new ReviewEditorStore();
		const editorDraftFor = (
			reviewId: ReviewId | null,
			{
				surface,
				target,
			}: { readonly surface: string; readonly target: string },
		) => editors.draft(reviewId, { surface, target });
		const view = renderNotes([], {
			activeReviewId: aReviewId("review-a"),
			editorDraftFor,
		});

		await fireEvent.click(screen.getByText("Add note"));
		await fireEvent.input(
			screen.getByPlaceholderText("Leave a note on this commit…"),
			{ target: { value: "note for first commit" } },
		);
		await fireEvent.click(screen.getByRole("button", { name: "Add note" }));

		await view.rerender({
			notes: [],
			repoPath: "/repo",
			commitOid: "different-commit",
			activeReviewId: aReviewId("review-a"),
			editorDraftFor,
		});
		await fireEvent.click(screen.getByText("Add note"));
		await fireEvent.input(
			screen.getByPlaceholderText("Leave a note on this commit…"),
			{ target: { value: "note for replacement commit" } },
		);

		firstSave.release(null);
		await tick();
		expect(
			screen.getByPlaceholderText("Leave a note on this commit…"),
		).toHaveValue("note for replacement commit");
	});

	it("reports a refused save and leaves the composed text on screen", async () => {
		host.refuses("add_commit_thread", {
			code: "archived",
			message: "review is published",
		});
		renderNotes();

		await fireEvent.click(screen.getByText("Add note"));
		await fireEvent.input(
			screen.getByPlaceholderText("Leave a note on this commit…"),
			{ target: { value: "a new note" } },
		);
		await fireEvent.click(screen.getByRole("button", { name: "Add note" }));

		await waitFor(() =>
			expect(toasts.items).toMatchObject([
				{ kind: "error", message: "review is published" },
			]),
		);
		expect(
			screen.getByPlaceholderText("Leave a note on this commit…"),
		).toHaveValue("a new note");
	});

	it("discards the composed text when the composer is cancelled", async () => {
		renderNotes();

		await fireEvent.click(screen.getByText("Add note"));
		await fireEvent.input(
			screen.getByPlaceholderText("Leave a note on this commit…"),
			{ target: { value: "abandoned" } },
		);
		await fireEvent.click(screen.getByText("Cancel"));
		await fireEvent.click(screen.getByText("Add note"));

		expect(
			screen.getByPlaceholderText("Leave a note on this commit…"),
		).toHaveValue("");
	});

	it("hides the notes chrome and active composer for Hide all", async () => {
		const { container, rerender } = renderNotes([], { reviewFilter: "none" });
		const root = container.querySelector(".commit-notes");

		expect(root).toHaveStyle({ display: "none" });
		expect(root).toHaveAttribute("aria-hidden", "true");
		expect(
			screen.queryByRole("button", { name: "Add note" }),
		).not.toBeInTheDocument();

		await rerender({
			notes: [],
			repoPath: "/repo",
			commitOid,
			reviewFilter: ALL_THREADS,
		});
		await fireEvent.click(screen.getByText("Add note"));
		await rerender({
			notes: [],
			repoPath: "/repo",
			commitOid,
			reviewFilter: "none",
		});

		expect(container.querySelector(".commit-notes")).toHaveStyle({
			display: "none",
		});
		expect(
			screen.queryByRole("textbox", {
				name: "Leave a note on this commit…",
			}),
		).not.toBeInTheDocument();
	});

	it("restores and saves an externally owned note after Hide all", async () => {
		const editors = new ReviewEditorStore();
		const editorDraftFor = (
			reviewId: ReviewId | null,
			{
				surface,
				target,
			}: { readonly surface: string; readonly target: string },
		) => editors.draft(reviewId, { surface, target });
		const view = renderNotes([], {
			activeReviewId: aReviewId("review-a"),
			editorDraftFor,
			reviewFilter: ALL_THREADS,
		});
		await fireEvent.click(screen.getByText("Add note"));
		await fireEvent.input(
			screen.getByPlaceholderText("Leave a note on this commit…"),
			{ target: { value: "retained commit note" } },
		);

		await view.rerender({
			notes: [],
			repoPath: "/repo",
			commitOid,
			activeReviewId: aReviewId("review-a"),
			editorDraftFor,
			reviewFilter: "none",
		});
		expect(
			screen.queryByPlaceholderText("Leave a note on this commit…"),
		).not.toBeVisible();
		view.unmount();
		renderNotes([], {
			activeReviewId: aReviewId("review-a"),
			editorDraftFor,
			reviewFilter: ALL_THREADS,
		});

		const restored = screen.getByPlaceholderText(
			"Leave a note on this commit…",
		);
		expect(restored).toHaveValue("retained commit note");
		await fireEvent.click(screen.getByRole("button", { name: "Add note" }));
		expect(host.sent("add_commit_thread")[0]).toEqual({
			path: "/repo",
			commitOid,
			text: "retained commit note",
			delivery: "send",
		});
	});
});
