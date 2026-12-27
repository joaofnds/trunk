import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import {
	addNoteButton,
	noteComposer,
	openNoteComposer,
	writeNote,
} from "../../__tests__/helpers/review/commit-note.js";
import { aReview } from "../../__tests__/helpers/review-fixture.js";
import {
	COMMIT_A,
	ReviewPanelHost,
} from "../../__tests__/helpers/review-panel-host.js";
import ReviewPanel from "./ReviewPanel.svelte";

let host: ReviewPanelHost;

beforeEach(() => {
	host = ReviewPanelHost.untilTestEnds();
	host.holds({ reviews: [aReview({ title: "Pass one" })] });
});

describe(ReviewPanel, () => {
	describe("a note on a commit", () => {
		it("says which review it lands in", async () => {
			await host.open();

			await openNoteComposer();

			expect(noteComposer().getByText("Pass one")).toBeInTheDocument();
		});

		it.each([
			{ way: "Add note", add: () => fireEvent.click(addNoteButton()) },
			{
				way: "Cmd-Enter",
				add: () =>
					fireEvent.keyDown(screen.getByRole("textbox"), {
						key: "Enter",
						metaKey: true,
					}),
			},
		])("is sent with $way", async ({ add }) => {
			await host.open();
			await openNoteComposer();
			await writeNote("a fresh note");

			await add();
			await repliesShown();

			expect(host.sent("add_commit_thread")).toEqual([
				{
					path: "/repo",
					commitOid: COMMIT_A,
					text: "a fresh note",
					delivery: "send",
				},
			]);
		});

		it.each([
			{ holding: "nothing", pending_count: 0, label: "Start a batch" },
			{ holding: "a batch", pending_count: 1, label: "Add to batch" },
		])(
			"is held back with $label in a review holding $holding",
			async ({ pending_count, label }) => {
				host.holds({ reviews: [aReview({ pending_count })] });
				await host.open();
				await openNoteComposer();
				await writeNote("a fresh note");

				await fireEvent.click(
					noteComposer().getByRole("button", { name: label }),
				);
				await repliesShown();

				expect(host.sent("add_commit_thread")).toMatchObject([
					{ delivery: "hold" },
				]);
			},
		);

		it.each([
			{ text: "", says: "nothing" },
			{ text: "   ", says: "only spaces" },
		])("cannot be added while it says $says", async ({ text }) => {
			await host.open();
			await openNoteComposer();

			await writeNote(text);

			expect(addNoteButton()).toBeDisabled();
		});

		it("is dropped on Escape", async () => {
			await host.open();
			await openNoteComposer();

			await fireEvent.keyDown(screen.getByRole("textbox"), { key: "Escape" });
			await repliesShown();

			expect(screen.queryByText("Note on aaaaaaa")).toBeNull();
		});

		it("keeps its commit and its text while the panel is closed", async () => {
			const props = host.propsWith();
			const first = await host.open(props);
			await openNoteComposer();
			await writeNote("unfinished note");
			first.unmount();

			await host.open(props);

			expect(noteComposer().getByRole("textbox")).toHaveValue(
				"unfinished note",
			);
		});
	});

	describe("a note being saved", () => {
		beforeEach(async () => {
			await host.open();
			await openNoteComposer();
			await writeNote("one note");
			host.holdNextReply("add_commit_thread");
		});

		it("is not saved twice by a second click", async () => {
			await fireEvent.click(addNoteButton());

			await fireEvent.click(addNoteButton());

			expect(addNoteButton()).toHaveAttribute("aria-busy", "true");
			expect(host.count("add_commit_thread")).toBe(1);
		});

		it("shows as busy the button the user pressed", async () => {
			const hold = noteComposer().getByRole("button", {
				name: "Start a batch",
			});

			await fireEvent.click(hold);

			expect(hold).toHaveAttribute("aria-busy", "true");
			expect(addNoteButton()).toBeDisabled();
		});
	});
});
