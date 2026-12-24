import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { press } from "../../__tests__/helpers/press-button.js";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { aReview } from "../../__tests__/helpers/review-fixture.js";
import { aReviewId } from "../../__tests__/helpers/review-ids.js";
import {
	composerHost,
	linesTaken,
	ShownComposer,
} from "../../__tests__/helpers/shown-composer.js";
import { toastsShown } from "../../__tests__/helpers/shown-toasts.js";
import CommentComposer from "./CommentComposer.svelte";

describe(CommentComposer, () => {
	let host: RepositoryReadHost;

	beforeEach(() => {
		host = composerHost();
	});

	it("invites Markdown while empty", async () => {
		const composer = await ShownComposer.show();

		expect(composer.field).toHaveAttribute(
			"placeholder",
			"Leave a comment… Markdown supported",
		);
	});

	describe("the lines the comment is on", () => {
		it("are named as a range", async () => {
			await ShownComposer.show({ captured: linesTaken(11, 12) });

			expect(screen.getByText("Comments on lines 11-12")).toBeVisible();
		});

		it("are named in the singular when there is one", async () => {
			await ShownComposer.show({ captured: linesTaken(11) });

			expect(screen.getByText("Comment on line 11")).toBeVisible();
		});

		it("are said to grow on a shift-click where the diff lets them", async () => {
			await ShownComposer.show({ extendable: true });

			expect(
				screen.getByText(/click a line number to extend/),
			).toHaveTextContent(
				"⇧ click a line number to extend · ⌘↵ to add comment",
			);
		});

		it("are not said to grow where the diff keeps them", async () => {
			await ShownComposer.show();

			expect(screen.queryByText(/to extend/)).toBeNull();
		});
	});

	describe("the review the comment lands in", () => {
		const activeReview = aReview({
			id: aReviewId("R3M9K7PW"),
			title: "Lane colors",
		});

		it("is named by its id and title", async () => {
			await ShownComposer.show({
				activeReview,
				activeReviewId: aReviewId("R3M9K7PW"),
			});

			expect(screen.getByText(/Lands in/)).toHaveTextContent(
				"Lands in R3M9K7PW Lane colors",
			);
		});

		// The review list and the active pointer are two reads, so the list can
		// fail or lag while the pointer stands, and the comment still lands there.
		it("is named by its id alone when the review list lacks it", async () => {
			await ShownComposer.show({
				activeReview: null,
				activeReviewId: aReviewId("R3M9K7PW"),
			});

			expect(screen.getByText(/Lands in/)).toHaveTextContent(
				"Lands in R3M9K7PW",
			);
		});

		it("is a new one when none is active", async () => {
			await ShownComposer.show({ activeReview: null });

			expect(screen.getByText(/Lands in/)).toHaveTextContent(
				"Lands in a new review",
			);
		});

		it.each([
			{ state: "with the review's title", review: activeReview },
			{ state: "with only the id", review: null },
		])("copies its id from the badge $state", async ({ review }) => {
			await ShownComposer.show({
				activeReview: review,
				activeReviewId: aReviewId("R3M9K7PW"),
			});

			await press("R3M9K7PW");

			expect(host.clipboard.text).toBe("R3M9K7PW");
			expect(toastsShown()).toEqual([
				{ message: "Copied R3M9K7PW", kind: "success" },
			]);
		});
	});
});
