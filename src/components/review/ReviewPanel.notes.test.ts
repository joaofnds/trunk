import { fireEvent, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { aReview } from "../../__tests__/helpers/review-fixture.js";
import {
	COMMIT_A,
	ReviewPanelHost,
} from "../../__tests__/helpers/review-panel-host.js";
import { ReviewEditorStore } from "../../lib/review/review-editors.svelte.js";

let host: ReviewPanelHost;

beforeEach(() => {
	host = ReviewPanelHost.untilTestEnds();
	host.holds({ reviews: [aReview({ title: "Pass one" })] });
});

async function openComposer(): Promise<void> {
	await fireEvent.click(screen.getAllByText("Add note")[0]);
	await repliesShown();
}

function composer() {
	return within(screen.getByRole("group", { name: "Note on aaaaaaa" }));
}

function addButton(): HTMLElement {
	return composer().getByRole("button", { name: "Add note" });
}

async function write(text: string): Promise<void> {
	await fireEvent.input(screen.getByRole("textbox"), {
		target: { value: text },
	});
}

describe("a note on a commit", () => {
	it("says which review it lands in", async () => {
		await host.open();

		await openComposer();

		expect(composer().getByText("Pass one")).toBeInTheDocument();
	});

	it.each([
		{ way: "Add note", add: () => fireEvent.click(addButton()) },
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
		await openComposer();
		await write("a fresh note");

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
			await openComposer();
			await write("a fresh note");

			await fireEvent.click(composer().getByRole("button", { name: label }));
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
		await openComposer();

		await write(text);

		expect(addButton()).toBeDisabled();
	});

	it("is dropped on Escape", async () => {
		await host.open();
		await openComposer();

		await fireEvent.keyDown(screen.getByRole("textbox"), { key: "Escape" });
		await repliesShown();

		expect(screen.queryByText("Note on aaaaaaa")).toBeNull();
	});

	it("keeps its commit and its text while the panel is closed", async () => {
		const editors = new ReviewEditorStore();
		const props = host.propsWith({
			editorNoteSessionFor: (reviewId, surface) =>
				editors.note(reviewId, surface),
		});
		const first = await host.open(props);
		await openComposer();
		await write("unfinished note");
		first.unmount();

		await host.open(props);

		expect(composer().getByRole("textbox")).toHaveValue("unfinished note");
	});
});

describe("a note being saved", () => {
	beforeEach(async () => {
		await host.open();
		await openComposer();
		await write("one note");
		host.holdNextReply("add_commit_thread");
	});

	it("is not saved twice by a second click", async () => {
		await fireEvent.click(addButton());

		await fireEvent.click(addButton());

		expect(addButton()).toHaveAttribute("aria-busy", "true");
		expect(host.count("add_commit_thread")).toBe(1);
	});

	it("shows as busy the button the user pressed", async () => {
		const hold = composer().getByRole("button", { name: "Start a batch" });

		await fireEvent.click(hold);

		expect(hold).toHaveAttribute("aria-busy", "true");
		expect(addButton()).toBeDisabled();
	});
});
