import { fireEvent, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import {
	confirmSending,
	sendOffer,
} from "../../__tests__/helpers/review/send-question.js";
import {
	aReview,
	FIXTURE_REVIEW_ID,
} from "../../__tests__/helpers/review-fixture.js";
import {
	lineThread,
	ReviewPanelHost,
} from "../../__tests__/helpers/review-panel-host.js";
import {
	errorsShown,
	toastsShown,
} from "../../__tests__/helpers/shown-toasts.js";
import ReviewPanel from "./ReviewPanel.svelte";

const HELD = lineThread("c1", "a held comment");

let host: ReviewPanelHost;

beforeEach(() => {
	host = ReviewPanelHost.untilTestEnds();
	host.holds({ threads: [HELD] });
});

describe(ReviewPanel, () => {
	describe("Send", () => {
		it("counts the comments it would send, replies included", async () => {
			host.holds({
				threads: [HELD],
				reviews: [aReview({ thread_count: 1, pending_count: 3 })],
			});

			await host.open();

			expect(sendOffer()).toHaveTextContent("Send 3");
		});

		it("is hidden while the review holds nothing back", async () => {
			host.holds({
				threads: [HELD],
				reviews: [aReview({ thread_count: 1, pending_count: 0 })],
			});

			await host.open();

			expect(sendOffer()).toBeNull();
		});
	});

	describe("the question before sending", () => {
		let question: HTMLElement;

		beforeEach(async () => {
			await host.open();
			await fireEvent.click(screen.getByRole("button", { name: "Send 1" }));
			await repliesShown();
			question = screen.getByRole("dialog", {
				name: `Send ${FIXTURE_REVIEW_ID}?`,
			});
		});

		it("says what sending does, and sends nothing yet", () => {
			expect(question).toHaveTextContent(
				"The agent will be able to read and reply to 1 held comment. Nothing is deleted.",
			);
			expect(host.commands).not.toContain("send_review");
		});

		it("sends the review's batch on Send", async () => {
			await confirmSending(question);

			expect(host.sent("send_review")).toEqual([
				{ path: "/repo", reviewId: FIXTURE_REVIEW_ID },
			]);
			expect(toastsShown()).toEqual([
				{ message: `${FIXTURE_REVIEW_ID} sent`, kind: "success" },
			]);
			expect(screen.queryByRole("dialog")).toBeNull();
		});

		it.each([
			{
				way: "Cancel",
				dismiss: () =>
					fireEvent.click(
						within(question).getByRole("button", { name: "Cancel" }),
					),
			},
			{
				way: "Escape",
				dismiss: () => fireEvent.keyDown(question, { key: "Escape" }),
			},
		])(
			"closes without sending on $way, and gives the focus back to the button",
			async ({ dismiss }) => {
				within(question).getByRole("button", { name: "Cancel" }).focus();

				await dismiss();
				await repliesShown();

				expect(screen.queryByRole("dialog")).toBeNull();
				expect(sendOffer()).toHaveFocus();
				expect(host.commands).not.toContain("send_review");
			},
		);

		it("closes on a press elsewhere, and leaves the focus where it is", async () => {
			const elsewhere = screen.getByRole("button", { name: "Archive" });
			elsewhere.focus();

			await fireEvent.pointerDown(elsewhere);

			expect(screen.queryByRole("dialog")).toBeNull();
			expect(elsewhere).toHaveFocus();
		});

		it("closes on a second press of the button that asked", async () => {
			const send = screen.getByRole("button", { name: "Send 1" });

			await fireEvent.pointerDown(send);
			await fireEvent.click(send);

			expect(screen.queryByRole("dialog")).toBeNull();
		});

		it("says why the review could not be sent, and keeps its comments", async () => {
			host.refuses("send_review", {
				code: "not_found",
				message: "No active review session",
			});

			await confirmSending(question);

			expect(errorsShown()).toEqual([
				"Could not send the review: No active review session",
			]);
			expect(screen.getByText(HELD.text)).toBeInTheDocument();
		});
	});
});
