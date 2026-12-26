import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { ShownReviewList } from "../../__tests__/helpers/review/shown-review-list.js";
import { aReview } from "../../__tests__/helpers/review-fixture.js";
import { fieldNamed, writeIn } from "../../__tests__/helpers/write-in.js";
import ReviewList from "./ReviewList.svelte";

const REVIEW = aReview();

function field(): HTMLTextAreaElement {
	return fieldNamed("Review title");
}

describe(ReviewList, () => {
	describe("the title editor", () => {
		let list: ShownReviewList;

		beforeEach(async () => {
			list = await ShownReviewList.of(REVIEW);
			await fireEvent.dblClick(list.row(REVIEW));
			await repliesShown();
		});

		it("holds the title, focused and selected, ready to type over", () => {
			expect(field()).toHaveFocus();
			expect(field()).toHaveValue(REVIEW.title);
			expect([field().selectionStart, field().selectionEnd]).toEqual([
				0,
				REVIEW.title.length,
			]);
		});

		it("saves the new title once it is left", async () => {
			await writeIn("Review title", "Renamed");

			await fireEvent.blur(field());
			await repliesShown();

			expect(list.host.sent("rename_review")).toEqual([
				{ path: "/repo", reviewId: REVIEW.id, title: "Renamed" },
			]);
		});

		it("keeps the old title when it is left blank", async () => {
			await writeIn("Review title", "   ");

			await fireEvent.blur(field());
			await repliesShown();

			expect(list.host.commands).not.toContain("rename_review");
		});
	});

	it("opens the title editor from the row's rename action", async () => {
		await ShownReviewList.of(REVIEW);

		await press(`Rename review ${REVIEW.id}`);

		expect(screen.getByLabelText("Review title")).toHaveFocus();
	});

	it("opens the title editor on an older default title as shown", async () => {
		await ShownReviewList.of(
			aReview({ title: `Review 2026-08-12 · ${REVIEW.id}` }),
		);

		await press(`Rename review ${REVIEW.id}`);

		expect(field()).toHaveValue("Review 2026-08-12");
	});
});
