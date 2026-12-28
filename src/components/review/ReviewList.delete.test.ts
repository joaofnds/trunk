import { screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { press } from "../../__tests__/helpers/press-button.js";
import { recordReveals } from "../../__tests__/helpers/reveal-recorder.js";
import {
	answerDeletion,
	askToDelete,
	deleteQuestion,
	pressEscape,
} from "../../__tests__/helpers/review/delete-question.js";
import { ShownReviewList } from "../../__tests__/helpers/review/shown-review-list.js";
import { aReview } from "../../__tests__/helpers/review-fixture.js";
import ReviewList from "./ReviewList.svelte";

const SEEN = aReview({
	title: "Auth review",
	visible_to_agent: true,
	thread_count: 2,
});

describe(ReviewList, () => {
	describe("asking to delete a review", () => {
		it("names what goes with it, the agent's access included", async () => {
			await askToDelete(SEEN);

			expect(deleteQuestion()).toHaveTextContent(
				"Delete Auth review and its 2 threads? The agent loses access to it. This cannot be undone.",
			);
		});

		it("says nothing of the agent for a review it never saw", async () => {
			await askToDelete({ ...SEEN, visible_to_agent: false, thread_count: 1 });

			expect(deleteQuestion()).toHaveTextContent(
				"Delete Auth review and its 1 thread? This cannot be undone.",
			);
		});

		it("puts the question mark right after the title of a review with no threads", async () => {
			await askToDelete({ ...SEEN, visible_to_agent: false, thread_count: 0 });

			expect(deleteQuestion()).toHaveTextContent(
				"Delete Auth review? This cannot be undone.",
			);
		});

		it("comes into view, since it opens below the review's row", async () => {
			const revealed = recordReveals();

			await askToDelete(SEEN);

			expect(revealed).toEqual([deleteQuestion()]);
		});

		it("says nothing of the agent for an archived review it no longer sees", async () => {
			const archived = { ...SEEN, archived: true, visible_to_agent: false };
			const list = await ShownReviewList.of(archived);
			await press("Archived 1");

			await list.choose(archived, "Delete");

			expect(deleteQuestion()).toHaveTextContent(
				"Delete Auth review and its 2 threads? This cannot be undone.",
			);
		});
	});

	describe("answering whether to delete a review", () => {
		let list: ShownReviewList;

		beforeEach(async () => {
			list = await ShownReviewList.of(SEEN);
			await list.choose(SEEN, "Delete");
		});

		it("deletes nothing before it is answered", () => {
			expect(list.host.commands).not.toContain("delete_review");
		});

		it("deletes the review once confirmed", async () => {
			await answerDeletion("Delete Review");

			expect(list.host.sent("delete_review")).toEqual([
				{ path: "/repo", reviewId: SEEN.id },
			]);
		});

		it("keeps the review on Cancel", async () => {
			await answerDeletion("Cancel");

			expect(screen.queryByRole("group", { name: /^Delete / })).toBeNull();
			expect(list.host.commands).not.toContain("delete_review");
		});

		it("starts on Cancel", () => {
			expect(
				within(deleteQuestion()).getByRole("button", { name: "Cancel" }),
			).toHaveFocus();
		});

		it("keeps the review on Escape, which reaches nothing else", async () => {
			const unhandled = await pressEscape();

			expect(screen.queryByRole("group", { name: /^Delete / })).toBeNull();
			expect(list.host.commands).not.toContain("delete_review");
			expect(unhandled).toBe(false);
		});

		it("hands the focus back to what asked", async () => {
			const opener = screen.getByRole("button", {
				name: `More actions for review ${SEEN.id}`,
			});
			await answerDeletion("Cancel");
			opener.focus();
			await list.choose(SEEN, "Delete");

			await pressEscape();

			expect(opener).toHaveFocus();
		});
	});
});
