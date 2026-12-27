import { fireEvent, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, onTestFinished } from "vitest";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import {
	cardSaying,
	focusedThread,
	focusOutside,
	LINES_AND_NOTE,
	press,
	pressOn,
} from "../../__tests__/helpers/review/review-panel-keys.js";
import { aReview } from "../../__tests__/helpers/review-fixture.js";
import { aReviewId } from "../../__tests__/helpers/review-ids.js";
import {
	commitThread,
	ONE_ON_MAIN,
	ReviewPanelHost,
} from "../../__tests__/helpers/review-panel-host.js";
import ReviewPanel from "./ReviewPanel.svelte";

let host: ReviewPanelHost;

beforeEach(() => {
	host = ReviewPanelHost.untilTestEnds();
	host.holds({ commits: ONE_ON_MAIN, threads: LINES_AND_NOTE });
});

describe(ReviewPanel, () => {
	describe("the panel leaves the keys alone", () => {
		it("while its tab is hidden", async () => {
			await host.open({ keysActive: false });

			await press("j");

			expect(focusedThread()).toBeNull();
		});

		it("when a control outside it has the focus", async () => {
			await host.open();
			const outside = focusOutside("button");

			await pressOn(outside, "j");

			expect(focusedThread()).toBeNull();
		});

		it("while the user types a reply", async () => {
			await host.open();
			await press("j");
			const reply = within(cardSaying("on the commit")).getByRole("textbox", {
				name: "Reply",
			});
			reply.focus();

			await pressOn(reply, "d");

			expect(host.commands).not.toContain("set_thread_state");
		});
	});

	it("takes the keys while the focus is in the reviews list", async () => {
		const reviewList = document.createElement("nav");
		const row = document.createElement("button");
		reviewList.append(row);
		document.body.append(reviewList);
		onTestFinished(() => reviewList.remove());
		await host.open({ reviewList });
		row.focus();

		await pressOn(row, "j");

		expect(focusedThread()).toHaveTextContent("on the commit");
	});

	describe("a panel that comes on screen", () => {
		it("takes the keys from the first thread", async () => {
			const props = host.propsWith({ shown: false });
			const view = await host.open(props);

			await view.rerender({ ...props, shown: true });
			await repliesShown();
			await press("j");

			expect(focusedThread()).toHaveTextContent("on the commit");
		});

		it("leaves the focus in the field the user is typing in", async () => {
			const props = host.propsWith({ shown: false });
			const view = await host.open(props);
			const field = focusOutside("input");

			await view.rerender({ ...props, shown: true });
			await repliesShown();

			expect(field).toHaveFocus();
		});

		it("puts the focus back on the thread whose code the user opened", async () => {
			const props = host.propsWith();
			const view = await host.open(props);
			await press("j");
			await fireEvent.click(
				screen.getByRole("button", { name: "Lines 10–12" }),
			);
			await view.rerender({ ...props, shown: false });
			focusOutside("button").remove();

			await view.rerender({ ...props, shown: true });
			await repliesShown();

			expect(cardSaying("on the lines")).toHaveFocus();
		});
	});

	describe("a tab that comes back", () => {
		const HIDDEN = { keysActive: false, tabActive: false };
		const BACK = { keysActive: true, tabActive: true };

		it("leaves the focus on the control the user was on", async () => {
			const control = focusOutside("button");
			const view = await host.open(HIDDEN);

			await view.rerender(BACK);
			await repliesShown();

			expect(control).toHaveFocus();
		});

		it("starts at the first thread of a review made active meanwhile", async () => {
			const view = await host.open(BACK);
			await press("j", "j");
			await view.rerender(HIDDEN);
			host.holds({
				activeReviewId: aReviewId("replacement"),
				reviews: [aReview({ id: aReviewId("replacement") })],
				threads: [
					commitThread("first", "first replacement note"),
					commitThread("second", "second replacement note"),
				],
			});
			await host.refresh();
			await view.rerender(BACK);

			await press("j");

			expect(focusedThread()).toHaveTextContent("first replacement note");
		});
	});
});
