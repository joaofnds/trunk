import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { aMarkup } from "../../__tests__/helpers/markup.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import {
	heldReply,
	sentReply,
} from "../../__tests__/helpers/review/sent-reply.js";
import { shownAtOnce } from "../../__tests__/helpers/review/shown-at-once.js";
import {
	lineComment,
	showThread,
} from "../../__tests__/helpers/review/thread-card.js";
import {
	fieldNamed,
	pressEscapeIn,
	sendWithKeys,
	writeIn,
} from "../../__tests__/helpers/write-in.js";
import { ThreadEditorSession } from "../../lib/review/review-editors.svelte.js";
import ThreadCard from "./ThreadCard.svelte";

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
	host.accepts("add_reply");
});

describe(ThreadCard, () => {
	describe("the reply field", () => {
		it("rests on one line beside the thread's actions", () => {
			showThread(lineComment.build());

			expect(fieldNamed("Reply")).toBeVisible();
			expect(
				screen.queryByRole("button", { name: /^(Reply|Cancel)$/ }),
			).not.toBeInTheDocument();
		});

		it("sends what it holds from its button", async () => {
			showThread(lineComment.build());
			await writeIn("Reply", "on it");

			await press("Reply");

			expect(host.sent("add_reply")).toEqual([sentReply("on it")]);
		});

		it("sends what it holds from the keyboard", async () => {
			showThread(lineComment.build());
			await writeIn("Reply", "on it");

			await sendWithKeys("Reply");

			expect(host.sent("add_reply")).toEqual([sentReply("on it")]);
		});

		it("empties once the reply is sent", async () => {
			showThread(lineComment.build());
			await writeIn("Reply", "on it");

			await press("Reply");

			expect(fieldNamed("Reply")).toHaveValue("");
		});

		it("keeps a reply the backend refused", async () => {
			host.refuses("add_reply", { code: "store", message: "locked" });
			showThread(lineComment.build());
			await writeIn("Reply", "keep this reply");

			await press("Reply");

			expect(fieldNamed("Reply")).toHaveValue("keep this reply");
		});

		it("keeps a half-written reply on Escape", async () => {
			showThread(lineComment.build());
			await writeIn("Reply", "half a thought");

			await pressEscapeIn("Reply");

			expect(fieldNamed("Reply")).toHaveValue("half a thought");
		});

		it("takes another reply after one sent from its preview", async () => {
			host.seedResponse("render_comment_preview", aMarkup("<p>first</p>"));
			showThread(lineComment.build());
			await writeIn("Reply", "first");
			await press("Preview");
			await press("Reply");

			await writeIn("Reply", "second");
			await press("Reply");

			expect(host.sent("add_reply")).toEqual([
				sentReply("first"),
				sentReply("second"),
			]);
		});
	});

	describe("holding a reply for later", () => {
		it("starts a batch with it", async () => {
			showThread(lineComment.build());
			await writeIn("Reply", "on it");

			await press("Start a Batch");

			expect(host.sent("add_reply")).toEqual([heldReply("on it")]);
		});

		it("shows the batch busy, not the reply, while it saves", async () => {
			host.holdNextReply("add_reply");
			showThread(lineComment.build());
			await writeIn("Reply", "on it");

			await press("Start a Batch");

			expect(
				screen.getByRole("button", { name: "Start a Batch" }),
			).toHaveAttribute("aria-busy", "true");
			expect(screen.getByRole("button", { name: "Reply" })).toBeDisabled();
		});

		describe("when its review holds a batch", () => {
			const batched = lineComment.with({ batch_held: true }).build();

			it("adds the reply to it", async () => {
				showThread(batched);
				await writeIn("Reply", "on it");

				await press("Add to Batch");

				expect(host.sent("add_reply")).toEqual([heldReply("on it")]);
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
			const editor = new ThreadEditorSession(shownAtOnce);
			const first = showThread(lineComment.build(), { editor });
			await writeIn("Reply", "unfinished reply");
			await press("Edit comment");
			await writeIn("Edit comment", "unfinished comment");
			first.unmount();

			showThread(lineComment.build(), { editor });

			expect(fieldNamed("Reply")).toHaveValue("unfinished reply");
			expect(fieldNamed("Edit comment")).toHaveValue("unfinished comment");
		});

		it("stays when the reply of a card it replaced is sent", async () => {
			const sending = host.holdNextReply("add_reply");
			const { rerender } = showThread(lineComment.build());
			await writeIn("Reply", "reply for the first card");
			await press("Reply");
			await rerender({ editor: new ThreadEditorSession(shownAtOnce) });
			await writeIn("Reply", "reply for the next card");

			sending.release();
			await repliesShown();

			expect(fieldNamed("Reply")).toHaveValue("reply for the next card");
		});

		it("can be written again once the reply it sent landed off screen", async () => {
			const sending = host.holdNextReply("add_reply");
			const first = new ThreadEditorSession(shownAtOnce);
			const { rerender } = showThread(lineComment.build(), { editor: first });
			await writeIn("Reply", "reply for the first card");
			await press("Reply");
			await rerender({ editor: new ThreadEditorSession(shownAtOnce) });
			sending.release();
			await repliesShown();

			await rerender({ editor: first });
			await writeIn("Reply", "reply after the first");
			await press("Reply");

			expect(host.sent("add_reply")).toEqual([
				sentReply("reply for the first card"),
				sentReply("reply after the first"),
			]);
		});

		it("sends one reply after another on a card come back", async () => {
			const editor = new ThreadEditorSession(shownAtOnce);
			const first = showThread(lineComment.build(), { editor });
			await fireEvent.focusIn(fieldNamed("Reply"));
			first.unmount();
			showThread(lineComment.build(), { editor });
			await writeIn("Reply", "returning reply");
			await press("Reply");

			await writeIn("Reply", "one more thought");
			await press("Reply");

			expect(host.sent("add_reply")).toEqual([
				sentReply("returning reply"),
				sentReply("one more thought"),
			]);
		});
	});
});
