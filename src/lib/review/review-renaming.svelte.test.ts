import { beforeEach, describe, expect, it } from "vitest";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { RenamedReview } from "../../__tests__/helpers/review/renamed-review.js";
import { aReview } from "../../__tests__/helpers/review-fixture.js";
import { ReviewRenaming } from "./review-renaming.svelte.js";

const REVIEW = aReview();

describe(ReviewRenaming, () => {
	let host: RepositoryReadHost;
	let review: RenamedReview;

	beforeEach(() => {
		host = RepositoryReadHost.untilTestEnds();
		host.seedResponse("rename_review", undefined);
		review = new RenamedReview("/repo");
		review.field.open(REVIEW);
	});

	it("keeps an update from restarting Trunk under a half-typed title", async () => {
		const installed = review.update.coordinator.install("2.0.0");

		await expect(installed).rejects.toThrow("Finish renaming the review");
		expect(review.update.calls).toEqual([]);
	});

	it("lets the update go on once the title is saved", async () => {
		review.field.typed = "Renamed";
		review.field.commit();
		await repliesShown();

		await review.update.coordinator.install("2.0.0");

		expect(host.sent("rename_review")).toEqual([
			{ path: "/repo", reviewId: REVIEW.id, title: "Renamed" },
		]);
		expect(review.update.calls).toEqual(["prepare", "install"]);
	});

	it("saves nothing when the field goes away after Escape", () => {
		review.field.press(new KeyboardEvent("keydown", { key: "Escape" }));

		review.field.commit();

		expect(review.field.holds(REVIEW)).toBe(false);
		expect(host.commands).not.toContain("rename_review");
	});
});
