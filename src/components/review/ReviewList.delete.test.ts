import { fireEvent, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { ShownReviewList } from "../../__tests__/helpers/review/shown-review-list.js";
import { aReview } from "../../__tests__/helpers/review-fixture.js";
import type { Review } from "../../lib/command-replies.js";
import ReviewList from "./ReviewList.svelte";

const SEEN = aReview({
	title: "Auth review",
	visible_to_agent: true,
	thread_count: 2,
});

function question(): HTMLElement {
	return screen.getByRole("group", { name: /^Delete / });
}

describe(ReviewList, () => {
	describe("asking to delete a review", () => {
		async function askToDelete(review: Review): Promise<void> {
			await ShownReviewList.of(review);
			await press(`Delete review ${review.id}`);
		}

		it("names what goes with it, the agent's access included", async () => {
			await askToDelete(SEEN);

			expect(question()).toHaveTextContent(
				"Delete Auth review and its 2 threads? The agent loses access to it. This can’t be undone.",
			);
		});

		it("says nothing of the agent for a review it never saw", async () => {
			await askToDelete({ ...SEEN, visible_to_agent: false, thread_count: 1 });

			expect(question()).toHaveTextContent(
				"Delete Auth review and its 1 thread? This can’t be undone.",
			);
		});

		it("puts the question mark right after the title of a review with no threads", async () => {
			await askToDelete({ ...SEEN, visible_to_agent: false, thread_count: 0 });

			expect(question()).toHaveTextContent(
				"Delete Auth review? This can’t be undone.",
			);
		});

		it("says nothing of the agent for an archived review it no longer sees", async () => {
			const archived = { ...SEEN, archived: true, visible_to_agent: false };
			await ShownReviewList.of(archived);
			await press("Archived 1");

			await press(`Delete review ${archived.id}`);

			expect(question()).toHaveTextContent(
				"Delete Auth review and its 2 threads? This can’t be undone.",
			);
		});
	});

	describe("answering whether to delete a review", () => {
		let list: ShownReviewList;

		beforeEach(async () => {
			list = await ShownReviewList.of(SEEN);
			await press(`Delete review ${SEEN.id}`);
		});

		async function answer(name: string): Promise<void> {
			await fireEvent.click(within(question()).getByRole("button", { name }));
			await repliesShown();
		}

		it("deletes nothing before it is answered", () => {
			expect(list.host.commands).not.toContain("delete_review");
		});

		it("deletes the review once confirmed", async () => {
			await answer("Delete review");

			expect(list.host.sent("delete_review")).toEqual([
				{ path: "/repo", reviewId: SEEN.id },
			]);
		});

		it("keeps the review on Cancel", async () => {
			await answer("Cancel");

			expect(screen.queryByRole("group", { name: /^Delete / })).toBeNull();
			expect(list.host.commands).not.toContain("delete_review");
		});
	});
});
