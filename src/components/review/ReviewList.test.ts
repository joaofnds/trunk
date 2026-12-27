import { fireEvent, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { getByTooltip } from "../../__tests__/helpers/by-tooltip.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { ShownReviewList } from "../../__tests__/helpers/review/shown-review-list.js";
import { aReview } from "../../__tests__/helpers/review-fixture.js";
import { aReviewId } from "../../__tests__/helpers/review-ids.js";
import ReviewList from "./ReviewList.svelte";

const ACTIVE = aReview();
const OPEN = aReview({
	id: aReviewId("READYRV1"),
	title: "Auth review",
	state: "open",
	visible_to_agent: true,
	thread_count: 2,
	unresolved_count: 1,
});
const LEGEND = "Active review. New comments land here.";

describe(ReviewList, () => {
	describe("two reviews", () => {
		let list: ShownReviewList;

		beforeEach(async () => {
			list = await ShownReviewList.of(ACTIVE, OPEN);
		});

		it("are each named by title, short id and state", () => {
			expect(list.row(OPEN)).toHaveTextContent("Auth review");
			expect(list.row(OPEN)).toHaveTextContent(OPEN.id);
			expect(list.row(OPEN)).toHaveTextContent("Open");
			expect(list.row(ACTIVE)).toHaveTextContent(ACTIVE.id);
		});

		it("name no state for the one without a thread", () => {
			expect(list.row(ACTIVE)).not.toHaveTextContent("Settled");
		});

		it("are counted at the head of the list", () => {
			expect(screen.getByRole("heading", { name: "Reviews 2" })).toBeVisible();
		});

		it("have the shown one alone marked as current", () => {
			expect(list.row(ACTIVE)).toHaveAttribute("aria-current", "true");
			expect(list.row(OPEN)).not.toHaveAttribute("aria-current");
		});

		it("offer no heading for archived ones", () => {
			expect(screen.queryByRole("button", { name: /^Archived/ })).toBeNull();
		});

		it("light a row's radio with it under the pointer", () => {
			expect(list.item(OPEN)).toHaveClass("hover:bg-hover");
		});

		it("keep the shown one in the selected color under the pointer", () => {
			expect(list.item(ACTIVE)).toHaveClass("bg-selected-row");
			expect(list.item(ACTIVE)).not.toHaveClass("hover:bg-hover");
		});

		it.each([
			{ row: "shown", review: ACTIVE },
			{ row: "other", review: OPEN },
		])(
			"paint the $row row's state once, on the item, so no second shade rings its radio",
			({ review }) => {
				expect(list.row(review).parentElement).not.toHaveClass(
					"hover:bg-hover",
				);
			},
		);

		describe("when the other one is pressed", () => {
			beforeEach(() => press(`Show review ${OPEN.id}`));

			it("show it", () => {
				expect(list.row(OPEN)).toHaveAttribute("aria-current", "true");
			});

			it("keep the active one active", () => {
				expect(list.radio(ACTIVE)).toHaveAttribute("aria-pressed", "true");
				expect(list.host.commands).not.toContain("set_active_review");
			});
		});

		it("offer to make the other one active", () => {
			expect(list.radio(OPEN)).toHaveAttribute("aria-pressed", "false");
			expect(list.radio(OPEN)).toHaveAttribute("data-tooltip", "Make active");
		});

		it("make the other one active from its radio", async () => {
			await press(`Active review ${OPEN.id}`);

			expect(list.host.sent("set_active_review")).toEqual([
				{ path: "/repo", reviewId: OPEN.id },
			]);
		});
	});

	describe("the active review", () => {
		let list: ShownReviewList;

		beforeEach(async () => {
			list = await ShownReviewList.of(ACTIVE);
		});

		it("says new comments land in it", () => {
			expect(list.radio(ACTIVE)).toHaveAttribute("aria-pressed", "true");
			expect(list.radio(ACTIVE)).toHaveAttribute(
				"data-tooltip",
				"Active: new comments land here",
			);
			expect(screen.getByText(LEGEND)).toBeVisible();
		});

		it("is not made active again", async () => {
			await press(`Active review ${ACTIVE.id}`);

			expect(list.host.commands).not.toContain("set_active_review");
		});

		it("keeps a date in its title on one line", () => {
			expect(screen.getByText("2026-08-12")).toHaveClass("whitespace-nowrap");
		});

		it.each(["Rename", "Delete"])(
			"keeps %s to its glyph, leaving the title the width",
			(action) => {
				expect(
					screen.getByRole("button", { name: `${action} review ${ACTIVE.id}` }),
				).not.toHaveClass("min-w-target");
			},
		);
	});

	it("shows an older default title without the id it repeated", async () => {
		const older = aReview({ title: `Review 2026-08-12 · ${ACTIVE.id}` });

		const list = await ShownReviewList.of(older);

		expect(
			within(list.row(older)).getByText("2026-08-12").parentElement,
		).toHaveTextContent(/^Review 2026-08-12$/);
	});

	it.each([
		{ unresolved: 1, shown: "1/2" },
		{ unresolved: 0, shown: "2" },
	])(
		"counts $unresolved unresolved of two threads as $shown",
		async ({ unresolved, shown }) => {
			await ShownReviewList.of({ ...OPEN, unresolved_count: unresolved });

			expect(
				getByTooltip(document.body, `${unresolved} unresolved of 2`)
					.textContent,
			).toBe(shown);
		},
	);

	describe("starting a review", () => {
		let list: ShownReviewList;

		beforeEach(async () => {
			list = await ShownReviewList.of(ACTIVE);
			list.creates(OPEN, [ACTIVE]);
		});

		it("shows the new one", async () => {
			await press("New review");

			expect(list.host.sent("create_review")).toEqual([{ path: "/repo" }]);
			expect(list.row(OPEN)).toHaveAttribute("aria-current", "true");
		});

		it("starts one for a double click", async () => {
			const create = screen.getByRole("button", { name: "New review" });
			await fireEvent.click(create, { detail: 1 });

			await fireEvent.click(create, { detail: 2 });
			await repliesShown();

			expect(list.host.count("create_review")).toBe(1);
		});
	});

	describe("archived reviews", () => {
		const ARCHIVED = { ...OPEN, archived: true };
		let list: ShownReviewList;

		beforeEach(async () => {
			list = await ShownReviewList.of(ACTIVE, ARCHIVED);
		});

		it("fold under their own heading, out of the count", () => {
			expect(screen.getByRole("heading", { name: "Reviews 1" })).toBeVisible();
			expect(
				screen.queryByRole("button", { name: `Show review ${ARCHIVED.id}` }),
			).toBeNull();
			expect(
				screen.getByRole("button", { name: "Archived 1" }),
			).toHaveAttribute("aria-expanded", "false");
		});

		it("show once their heading is pressed", async () => {
			await press("Archived 1");

			expect(list.row(ARCHIVED)).toBeVisible();
		});

		it("cannot be made active", async () => {
			await press("Archived 1");

			expect(
				screen.queryByRole("button", { name: `Active review ${ARCHIVED.id}` }),
			).toBeNull();
			expect(
				getByTooltip(document.body, "Archived: unarchive to make it active"),
			).toBeVisible();
		});
	});

	it("leaves the legend out while no open review has a marker to explain", async () => {
		await ShownReviewList.of(aReview({ archived: true }));

		expect(screen.queryByText(LEGEND)).toBeNull();
	});
});
