import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { aMarkup } from "../../__tests__/helpers/markup.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import {
	aLineComment,
	showThread,
} from "../../__tests__/helpers/thread-card.js";
import {
	fieldNamed,
	sendWithKeys,
	writeIn,
} from "../../__tests__/helpers/write-in.js";
import type { Thread } from "../../lib/command-replies.js";
import {
	ReviewEditorStore,
	ThreadEditorSession,
} from "../../lib/review/review-editors.svelte.js";
import ThreadCard from "./ThreadCard.svelte";

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
	host.accepts("add_reply");
});

function sent(text: string) {
	return { path: "/repo", threadId: "c1", text, delivery: "send" };
}

function held(text: string) {
	return { path: "/repo", threadId: "c1", text, delivery: "hold" };
}

describe(ThreadCard, () => {
	describe("the reply field", () => {
		it("rests on one line beside the thread's actions", () => {
			showThread(aLineComment());

			expect(fieldNamed("Reply")).toBeVisible();
			expect(
				screen.queryByRole("button", { name: /^(Reply|Cancel)$/ }),
			).not.toBeInTheDocument();
		});

		it("sends what it holds from its button", async () => {
			showThread(aLineComment());
			await writeIn("Reply", "on it");

			await press("Reply");

			expect(host.sent("add_reply")).toEqual([sent("on it")]);
		});

		it("sends what it holds from the keyboard", async () => {
			showThread(aLineComment());
			await writeIn("Reply", "on it");

			await sendWithKeys("Reply");

			expect(host.sent("add_reply")).toEqual([sent("on it")]);
		});

		it("empties once the reply is sent", async () => {
			showThread(aLineComment());
			await writeIn("Reply", "on it");

			await press("Reply");

			expect(fieldNamed("Reply")).toHaveValue("");
		});

		it("keeps a reply the backend refused", async () => {
			host.refuses("add_reply", { code: "store", message: "locked" });
			showThread(aLineComment());
			await writeIn("Reply", "keep this reply");

			await press("Reply");

			expect(fieldNamed("Reply")).toHaveValue("keep this reply");
		});

		it("takes another reply after one sent from its preview", async () => {
			host.seedResponse("render_comment_preview", aMarkup("<p>first</p>"));
			showThread(aLineComment());
			await writeIn("Reply", "first");
			await press("Preview");
			await press("Reply");

			await writeIn("Reply", "second");
			await press("Reply");

			expect(host.sent("add_reply")).toEqual([sent("first"), sent("second")]);
		});
	});

	describe("holding a reply for later", () => {
		it("starts a batch with it", async () => {
			showThread(aLineComment());
			await writeIn("Reply", "on it");

			await press("Start a batch");

			expect(host.sent("add_reply")).toEqual([held("on it")]);
		});

		it("shows the batch busy, not the reply, while it saves", async () => {
			host.holdNextReply("add_reply");
			showThread(aLineComment());
			await writeIn("Reply", "on it");

			await press("Start a batch");

			expect(
				screen.getByRole("button", { name: "Start a batch" }),
			).toHaveAttribute("aria-busy", "true");
			expect(screen.getByRole("button", { name: "Reply" })).toBeDisabled();
		});

		describe("when its review holds a batch", () => {
			const batched = aLineComment({ batch_held: true });

			it("adds the reply to it", async () => {
				showThread(batched);
				await writeIn("Reply", "on it");

				await press("Add to batch");

				expect(host.sent("add_reply")).toEqual([held("on it")]);
			});

			it("offers no way to send a reply alone", async () => {
				showThread(batched);

				await writeIn("Reply", "on it");

				expect(
					screen.queryByRole("button", { name: /^(Reply|Start a batch)$/ }),
				).not.toBeInTheDocument();
			});
		});
	});

	describe("a draft across the card's lives", () => {
		it("is there when the card comes back", async () => {
			const editorSession = new ThreadEditorSession();
			const first = showThread(aLineComment(), { editorSession });
			await writeIn("Reply", "unfinished reply");
			await press("Edit comment");
			await writeIn("Edit comment", "unfinished comment");
			first.unmount();

			showThread(aLineComment(), { editorSession });

			expect(fieldNamed("Reply")).toHaveValue("unfinished reply");
			expect(fieldNamed("Edit comment")).toHaveValue("unfinished comment");
		});

		it("stays when the reply of a card it replaced is sent", async () => {
			const sending = host.holdNextReply("add_reply");
			const { rerender } = showThread(aLineComment(), {
				editorSession: new ThreadEditorSession(),
			});
			await writeIn("Reply", "reply for the first card");
			await press("Reply");
			await rerender({ editorSession: new ThreadEditorSession() });
			await writeIn("Reply", "reply for the next card");

			sending.release(null);
			await repliesShown();

			expect(fieldNamed("Reply")).toHaveValue("reply for the next card");
		});

		it("can be written again once the reply it sent landed off screen", async () => {
			const sending = host.holdNextReply("add_reply");
			const firstSession = new ThreadEditorSession();
			const { rerender } = showThread(aLineComment(), {
				editorSession: firstSession,
			});
			await writeIn("Reply", "reply for the first card");
			await press("Reply");
			await rerender({ editorSession: new ThreadEditorSession() });
			sending.release(null);
			await repliesShown();

			await rerender({ editorSession: firstSession });
			await writeIn("Reply", "reply after the first");
			await press("Reply");

			expect(host.sent("add_reply")).toEqual([
				sent("reply for the first card"),
				sent("reply after the first"),
			]);
		});

		it("sends one reply after another on a card come back", async () => {
			const editors = new ReviewEditorStore();
			const editorSessionForThread = ({ review_id, id }: Thread) =>
				editors.thread(review_id, "review-panel", id);
			const first = showThread(aLineComment(), { editorSessionForThread });
			await fireEvent.focusIn(fieldNamed("Reply"));
			first.unmount();
			showThread(aLineComment(), { editorSessionForThread });
			await writeIn("Reply", "returning reply");
			await press("Reply");

			await writeIn("Reply", "one more thought");
			await press("Reply");

			expect(host.sent("add_reply")).toEqual([
				sent("returning reply"),
				sent("one more thought"),
			]);
		});
	});
});
