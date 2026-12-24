import { fireEvent, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { aReplyId } from "../../__tests__/helpers/review-ids.js";
import {
	aReply,
	aStateChange,
} from "../../__tests__/helpers/thread-fixture.js";
import {
	repliesInOrder,
	shownEntries,
	showReplies,
} from "../../__tests__/helpers/thread-replies.js";
import { fieldNamed, writeIn } from "../../__tests__/helpers/write-in.js";
import type { ThreadFollow } from "../../lib/command-replies.js";
import type { Markup } from "../../lib/markup.js";
import { ThreadEditorSession } from "../../lib/review/review-editors.svelte.js";
import ThreadReplies from "./ThreadReplies.svelte";

const oneReply = [
	aReply({ id: aReplyId("r1"), text: "original", channel: "human" }),
];

function aFollow(createdAt: number): ThreadFollow {
	return {
		from: "d6348df0b8d4f6a9c1e2b3d4f5a6b7c8d9e0f1a2",
		to: "1c0540b0b8d4f6a9c1e2b3d4f5a6b7c8d9e0f1a2",
		created_at: createdAt,
	};
}

describe(ThreadReplies, () => {
	it("dims what the replies of a dismissed thread say", () => {
		const { container } = showReplies({ replies: oneReply, dismissed: true });

		expect(container.querySelector(".thread-replies")).toHaveClass(
			"thread-replies-dismissed",
		);
	});

	it("keeps the replies of any other thread strong", () => {
		const { container } = showReplies({ replies: oneReply, dismissed: false });

		expect(container.querySelector(".thread-replies")).not.toHaveClass(
			"thread-replies-dismissed",
		);
	});

	it.each(["Edit reply", "Delete reply"])(
		"keeps %s in sight without waiting for the pointer",
		(name) => {
			showReplies({ replies: oneReply });

			expect(
				screen.getByRole("button", { name }).closest(".opacity-0"),
			).toBeNull();
		},
	);

	describe("the order of what happened", () => {
		it("puts a state change between the replies it came between", () => {
			const { container } = showReplies({
				replies: repliesInOrder(2),
				history: [
					aStateChange({
						state: "addressed",
						channel: "agent",
						commit: "a3f9c21e0b8d4f6a9c1e2b3d4f5a6b7c8d9e0f1a",
						created_at: 1.5,
					}),
				],
			});

			expect(shownEntries(container)).toEqual([
				expect.stringContaining("reply 1"),
				expect.stringMatching(/^Agent marked addressed in a3f9c21 · /),
				expect.stringContaining("reply 2"),
			]);
		});

		it("puts a follow onto a rewritten commit between the replies it came between", () => {
			const { container } = showReplies({
				replies: repliesInOrder(2),
				follows: [aFollow(1.5)],
			});

			expect(shownEntries(container)).toEqual([
				expect.stringContaining("reply 1"),
				expect.stringMatching(
					/^Followed its commit from d6348df to 1c0540b · /,
				),
				expect.stringContaining("reply 2"),
			]);
		});

		it("puts a reply before a state change before a follow of the same second", () => {
			const { container } = showReplies({
				replies: repliesInOrder(1),
				history: [aStateChange({ created_at: 1 })],
				follows: [aFollow(1)],
			});

			expect(shownEntries(container)).toEqual([
				expect.stringContaining("reply 1"),
				expect.stringContaining("marked addressed"),
				expect.stringContaining("Followed its commit"),
			]);
		});

		it("says who reopened the thread", () => {
			const { container } = showReplies({
				history: [aStateChange({ state: "open", channel: "human" })],
			});

			expect(shownEntries(container)).toEqual([
				expect.stringMatching(/^You reopened/),
			]);
		});
	});

	describe("a long history", () => {
		it("keeps four replies whole", () => {
			showReplies({ replies: repliesInOrder(4) });

			expect(screen.getByText("reply 1")).toBeInTheDocument();
			expect(
				screen.queryByRole("button", { name: /^Show / }),
			).not.toBeInTheDocument();
		});

		it("folds away all but the last three of five replies", () => {
			const { container } = showReplies({ replies: repliesInOrder(5) });

			expect(shownEntries(container)).toEqual([
				expect.stringContaining("reply 3"),
				expect.stringContaining("reply 4"),
				expect.stringContaining("reply 5"),
			]);
		});

		it("counts a state change among the entries it folds away", () => {
			showReplies({
				replies: repliesInOrder(4),
				history: [aStateChange({ created_at: 0 })],
			});

			expect(
				screen.getByRole("button", { name: "Show earlier activity (2)" }),
			).toBeInTheDocument();
		});

		it("keeps the newest reply on screen under later state changes", () => {
			showReplies({
				replies: repliesInOrder(3),
				history: [4, 5, 6].map((created_at) => aStateChange({ created_at })),
			});

			expect(screen.getByText("reply 3")).toBeInTheDocument();
			expect(screen.queryByText("reply 2")).not.toBeInTheDocument();
		});

		it("shows the faces of the authors it hides", () => {
			const [first, second, ...rest] = repliesInOrder(5);

			showReplies({
				replies: [
					{ ...first, channel: "agent" },
					{ ...second, channel: "human" },
					...rest,
				],
			});

			const more = screen.getByRole("button", {
				name: "Show 2 earlier replies",
			});
			expect(
				more.querySelector('[title="Agent (via trunk CLI)"]'),
			).toBeVisible();
			expect(more.querySelector('[title="You"]')).toBeVisible();
		});

		it("opens from its button, which keeps the focus", async () => {
			showReplies({ replies: repliesInOrder(5) });
			const disclosure = screen.getByRole("button", {
				name: "Show 2 earlier replies",
			});

			await fireEvent.click(disclosure);

			expect(screen.getByText("reply 1")).toBeInTheDocument();
			expect(disclosure).toHaveAccessibleName("Hide earlier replies");
			expect(disclosure).toHaveAttribute("aria-expanded", "true");
			expect(disclosure).toHaveFocus();
		});

		it("folds again from the same button", async () => {
			showReplies({ replies: repliesInOrder(5) });
			const disclosure = screen.getByRole("button", {
				name: "Show 2 earlier replies",
			});
			await fireEvent.click(disclosure);

			await fireEvent.click(disclosure);

			expect(screen.queryByText("reply 1")).not.toBeInTheDocument();
			expect(disclosure).toHaveAccessibleName("Show 2 earlier replies");
			expect(disclosure).toHaveAttribute("aria-expanded", "false");
			expect(disclosure).toHaveFocus();
		});

		it("is still open when the thread comes back", async () => {
			const editorSession = new ThreadEditorSession();
			const first = showReplies({ replies: repliesInOrder(5), editorSession });
			await press("Show 2 earlier replies");
			first.unmount();

			showReplies({ replies: repliesInOrder(5), editorSession });

			expect(screen.getByText("reply 1")).toBeInTheDocument();
		});
	});

	describe("editing a reply", () => {
		it("closes once the save lands", async () => {
			showReplies({ replies: oneReply, onreplyedit: async () => true });
			await press("Edit reply");
			await writeIn("Edit reply", "saved edit");

			await press("Save");

			expect(
				screen.queryByRole("textbox", { name: "Edit reply" }),
			).not.toBeInTheDocument();
		});

		it("stays open when the save is refused", async () => {
			const edits: [string, string][] = [];
			showReplies({
				replies: oneReply,
				onreplyedit: async (id, text) => {
					edits.push([id, text]);
					return false;
				},
			});
			await press("Edit reply");
			await writeIn("Edit reply", "refused edit");

			await press("Save");

			expect(fieldNamed("Edit reply")).toHaveValue("refused edit");
			expect(edits).toEqual([["r1", "refused edit"]]);
		});

		it("stays when the save of a thread it replaced lands", async () => {
			const saving = Promise.withResolvers<boolean>();
			const { rerender } = showReplies({
				replies: oneReply,
				onreplyedit: () => saving.promise,
				editorSession: new ThreadEditorSession(),
			});
			await press("Edit reply");
			await writeIn("Edit reply", "edit for the first card");
			await press("Save");
			await rerender({ editorSession: new ThreadEditorSession() });
			await press("Edit reply");
			await writeIn("Edit reply", "edit for the next card");

			saving.resolve(true);
			await repliesShown();

			expect(fieldNamed("Edit reply")).toHaveValue("edit for the next card");
		});

		it("keeps its field and its selection when a new reply moves it into the earlier ones", async () => {
			const { rerender } = showReplies({ replies: repliesInOrder(5) });
			const [editFirstShown] = screen.getAllByRole("button", {
				name: "Edit reply",
			});
			await fireEvent.click(editFirstShown);
			const field = fieldNamed("Edit reply");
			field.setSelectionRange(2, 4);

			await rerender({ replies: repliesInOrder(6) });

			expect(fieldNamed("Edit reply")).toBe(field);
			expect(field).toHaveValue("reply 3");
			expect(field).toHaveFocus();
			expect([field.selectionStart, field.selectionEnd]).toEqual([2, 4]);
		});

		it("holds the earlier replies open while it is one of them", async () => {
			const { rerender } = showReplies({ replies: repliesInOrder(5) });
			const [editFirstShown] = screen.getAllByRole("button", {
				name: "Edit reply",
			});
			await fireEvent.click(editFirstShown);

			await rerender({ replies: repliesInOrder(6) });

			expect(
				screen.getByRole("button", { name: "Hide earlier replies" }),
			).toHaveAttribute("aria-disabled", "true");
		});

		it("is on screen when the thread comes back, however old the reply", async () => {
			const editorSession = new ThreadEditorSession();
			const first = showReplies({ replies: repliesInOrder(5), editorSession });
			await press("Show 2 earlier replies");
			const [editOldest] = screen.getAllByRole("button", {
				name: "Edit reply",
			});
			await fireEvent.click(editOldest);
			await writeIn("Edit reply", "keep this older edit");
			first.unmount();

			showReplies({ replies: repliesInOrder(5), editorSession });

			expect(fieldNamed("Edit reply")).toHaveValue("keep this older edit");
		});
	});

	describe("when a reply's text arrives as no Markup", () => {
		// What a server on another machine can answer with, past the cleaning its
		// markup gets on arrival here.
		it.each([
			["a bare string", "<img src=x onerror=alert(1)>"],
			["null", null],
		])("injects nothing for %s", (_, arrived) => {
			const { container } = showReplies({
				replies: [
					aReply({
						id: aReplyId("r1"),
						text_html: arrived as unknown as Markup,
					}),
				],
			});

			expect(
				container.querySelector("[data-thread-reply-body]"),
			).toBeEmptyDOMElement();
		});
	});
});
