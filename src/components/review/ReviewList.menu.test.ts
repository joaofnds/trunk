import { beforeEach, describe, expect, it } from "vitest";
import { press } from "../../__tests__/helpers/press-button.js";
import { ShownReviewList } from "../../__tests__/helpers/review/shown-review-list.js";
import { aReview } from "../../__tests__/helpers/review-fixture.js";
import ReviewList from "./ReviewList.svelte";

const REVIEW = aReview();
const ARCHIVED = { ...REVIEW, archived: true };

describe(ReviewList, () => {
	describe("a review's menu", () => {
		let list: ShownReviewList;

		beforeEach(async () => {
			list = await ShownReviewList.of(REVIEW);
		});

		it("offers what can be done to the review", async () => {
			await list.openMenu(REVIEW);

			expect(list.menu()).toEqual(["Rename", "Archive", "Delete"]);
		});

		it("opens from a right-click on the review too", async () => {
			await list.rightClick(REVIEW);

			expect(list.menu()).toEqual(["Rename", "Archive", "Delete"]);
		});

		it("archives the review", async () => {
			await list.choose(REVIEW, "Archive");

			expect(list.host.sent("archive_review")).toEqual([
				{ path: "/repo", reviewId: REVIEW.id },
			]);
		});
	});

	describe("an archived review's menu", () => {
		let list: ShownReviewList;

		beforeEach(async () => {
			list = await ShownReviewList.of(ARCHIVED);
			await press("Archived 1");
		});

		it("offers to bring it back in place of archiving it", async () => {
			await list.openMenu(ARCHIVED);

			expect(list.menu()).toEqual(["Rename", "Unarchive", "Delete"]);
		});

		it("brings the review back", async () => {
			await list.choose(ARCHIVED, "Unarchive");

			expect(list.host.sent("unarchive_review")).toEqual([
				{ path: "/repo", reviewId: ARCHIVED.id },
			]);
		});
	});
});
