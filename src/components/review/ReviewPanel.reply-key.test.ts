import { fireEvent, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { aMarkup } from "../../__tests__/helpers/markup.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import {
	clickInNote,
	repliedNote,
	replyField,
} from "../../__tests__/helpers/review/replied-note.js";
import {
	cardSaying,
	LINES_AND_NOTE,
	press,
	pressOn,
} from "../../__tests__/helpers/review/review-panel-keys.js";
import {
	commitThread,
	ONE_ON_MAIN,
	ReviewPanelHost,
} from "../../__tests__/helpers/review-panel-host.js";
import { aReply } from "../../__tests__/helpers/thread-fixture.js";
import ReviewPanel from "./ReviewPanel.svelte";

let host: ReviewPanelHost;

beforeEach(() => {
	host = ReviewPanelHost.untilTestEnds();
	host.holds({ commits: ONE_ON_MAIN, threads: LINES_AND_NOTE });
});

describe(ReviewPanel, () => {
	describe("R", () => {
		it("starts a reply to the focused thread", async () => {
			await host.open();

			await press("j", "r");

			expect(replyField()).toHaveFocus();
		});

		it("unfolds the thread for its reply", async () => {
			await host.open();
			await press("j");
			await clickInNote("Collapse thread");

			await press("r");

			expect(replyField()).toHaveFocus();
		});

		it.each([
			{ reply: "an empty reply", text: "" },
			{ reply: "a draft", text: "A draft to finish" },
		])("goes back to writing $reply from its preview", async ({ text }) => {
			await host.open();
			await press("j", "r");
			const field = replyField();
			await fireEvent.input(field, { target: { value: text } });
			await clickInNote("Preview");
			repliedNote().focus();

			await press("r");

			expect(field).toBeVisible();
			expect(field).toHaveFocus();
			expect(field).toHaveValue(text);
		});

		it("goes back to writing from a link in the preview", async () => {
			await host.open();
			await press("j", "r");
			const field = replyField();
			await fireEvent.input(field, {
				target: { value: "[docs](https://example.org)" },
			});
			host.seedResponse(
				"render_comment_preview",
				aMarkup('<p><a href="https://example.org">docs</a></p>'),
			);
			await clickInNote("Preview");
			const link = await within(repliedNote()).findByRole("link", {
				name: "docs",
			});
			link.focus();

			await pressOn(link, "r");

			expect(field).toHaveFocus();
			expect(field).toHaveValue("[docs](https://example.org)");
		});

		it.each(["Edit comment", "Edit reply"])(
			"starts a reply in a folded thread with %s open, and keeps the edit",
			async (editor) => {
				host.holds({
					commits: ONE_ON_MAIN,
					threads: [
						{
							...commitThread("note", "on the commit"),
							replies: [aReply({ text: "prior reply" })],
						},
					],
				});
				await host.open();
				await press("j");
				const card = repliedNote();
				await clickInNote(editor);
				await fireEvent.input(
					within(card).getByRole("textbox", { name: editor }),
					{ target: { value: "unfinished edit" } },
				);
				await fireEvent.click(
					within(card).getByRole("button", { name: "Collapse thread" }),
				);
				card.focus();

				await press("r");

				expect(
					within(card).getByRole("textbox", { name: "Reply" }),
				).toHaveFocus();
				expect(within(card).getByRole("textbox", { name: editor })).toHaveValue(
					"unfinished edit",
				);
			},
		);

		it("lets go of the focus the user moves before the reply opens", async () => {
			await host.open();
			await press("j");
			await clickInNote("Collapse thread");
			repliedNote().focus();
			const other = cardSaying("on the lines");
			repliedNote().dispatchEvent(
				new KeyboardEvent("keydown", { bubbles: true, key: "r" }),
			);

			other.focus();
			await repliesShown();

			expect(other).toHaveFocus();
		});
	});
});
