import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { openDiffOf } from "./__tests__/helpers/app/one-file-commits.js";
import {
	REPO_A,
	REPO_B,
	RestoredApp,
	reviewCount,
} from "./__tests__/helpers/app/restored-app.js";
import { doneReview, openReview } from "./__tests__/helpers/stored-reviews.js";
import App from "./App.svelte";

describe(App, () => {
	describe("review filter", () => {
		it("narrows every repository tab to the preset the panel picks", async () => {
			const app = RestoredApp.withTwoTabs();
			app.reviews.seed(REPO_A, openReview());
			app.reviews.seed(REPO_B, doneReview());
			app.start();
			await app.enterReviewOfCommits();
			await app.pickPreset("Settled");
			const inA = reviewCount();

			await app.showTab("B");

			expect([inA, reviewCount()]).toEqual([null, 1]);
		});

		it("counts only the threads of the review picked", async () => {
			const app = RestoredApp.withOneTab();
			app.reviews.seed(REPO_A, openReview(), doneReview([]));
			app.start();
			await app.enterReviewOfCommits();

			await app.activateReview("review-done");
			const inTheEmptyOne = reviewCount();
			await app.activateReview("review-open");

			expect([inTheEmptyOne, reviewCount()]).toEqual([null, 1]);
		});

		describe("when a preset was picked before the last launch", () => {
			let app: RestoredApp;

			beforeEach(async () => {
				app = RestoredApp.withOneTab();
				app.reviews.seed(REPO_A, openReview());
				app.start();
				await app.enterReviewOfCommits();
				await app.pickPreset("Settled");

				await app.relaunch();
			});

			it("opens on every thread", () => {
				expect(reviewCount()).toBe(1);
			});

			it("keeps nothing of the preset", () => {
				expect(app.savedPreference("review_filter")).toBeUndefined();
			});
		});

		it("offers Comment File in a graph diff", async () => {
			const app = RestoredApp.withOneTab();
			app.commits.seed(REPO_A, "commit-a", "a.ts");
			app.start();

			await openDiffOf("a.ts");

			expect(
				screen.getByRole("button", { name: "Comment File" }),
			).toBeVisible();
		});
	});
});
