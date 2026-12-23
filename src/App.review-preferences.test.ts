import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { openDiffOf } from "./__tests__/helpers/one-file-commits.js";
import { repliesShown } from "./__tests__/helpers/replies-shown.js";
import {
	presetButton,
	REPO_A,
	RestoredApp,
	reviewCount,
} from "./__tests__/helpers/restored-app.js";
import { openReview } from "./__tests__/helpers/stored-reviews.js";

/** What the toolbar offers while threads are hidden. */
const showThreads = () =>
	screen.getByRole("button", { name: "Show review threads" });

/** What the toolbar offers while threads show. */
const hideThreads = () =>
	screen.getByRole("button", { name: "Hide review threads" });

let app: RestoredApp;

beforeEach(() => {
	app = RestoredApp.withOneTab();
	app.reviews.seed(REPO_A, openReview());
});

describe("App review preference", () => {
	it.each([
		{ name: "no preference", saved: {} },
		{
			name: "a preference it does not know",
			saved: { review_filter: "legacy-toggle" },
		},
		{
			name: "a single-state filter from before the presets",
			saved: { review_filter: "done" },
		},
	])(
		"shows every thread over $name saved, converting nothing",
		async ({ saved }) => {
			app.savePreferences({ show_inline_comments: false, ...saved });

			app.start();
			await repliesShown();

			expect(hideThreads()).toBeVisible();
			expect(app.host.sent("prefs_set")).toEqual([]);
			expect(app.host.sent("prefs_get")).not.toContainEqual({
				key: "show_inline_comments",
			});
		},
	);

	it("shows the threads and reports a preference it could not read", async () => {
		app.refusePreferenceRead("review_filter");

		app.start();
		await repliesShown();

		expect(hideThreads()).toBeVisible();
		expect(
			screen.getByText("Could not load hidden review threads"),
		).toBeVisible();
	});

	it("keeps the user's choice when the saved one arrives later", async () => {
		const read = app.holdPreferenceRead("review_filter");
		app.start();
		await read.entered;
		await app.hideReviewThreads();
		await fireEvent.click(showThreads());

		read.release("none");
		await repliesShown();

		expect(hideThreads()).toBeVisible();
	});
});

describe("App hidden review threads", () => {
	it("stay hidden after a relaunch", async () => {
		app.start();
		await app.hideReviewThreads();

		await app.relaunch();

		expect(showThreads()).toBeVisible();
	});

	it("are hidden and reported when the choice cannot be saved", async () => {
		app.refusePreferenceWrite("review_filter");
		app.start();

		await app.hideReviewThreads();

		expect(showThreads()).toBeVisible();
		expect(
			screen.getByText("Could not save hidden review threads"),
		).toBeVisible();
	});

	it("show in the review panel", async () => {
		app.start();
		await app.hideReviewThreads();

		await app.enterReviewOfCommits();

		expect(screen.getByText("open thread")).toBeVisible();
	});

	it("still count on the Review button", async () => {
		app.start();

		await app.hideReviewThreads();

		expect(reviewCount()).toBe(1);
	});

	it("stay hidden when the panel picks a preset", async () => {
		app.start();
		await app.hideReviewThreads();
		await app.enterReviewOfCommits();

		await app.pickPreset("Settled");

		expect(await presetButton("Settled")).toHaveAttribute(
			"aria-pressed",
			"true",
		);
		expect(showThreads()).toBeVisible();
	});

	it("leave Comment on a file in the review panel", async () => {
		app.start();
		await app.hideReviewThreads();

		await app.enterReviewOfCommits();

		expect(
			screen.getByRole("button", { name: "Comment on a file…" }),
		).toBeVisible();
	});

	it("take Comment File out of a graph diff", async () => {
		app.commits.seed(REPO_A, "commit-a", "a.ts");
		app.start();
		await app.hideReviewThreads();

		await openDiffOf("a.ts");

		expect(screen.getByText(`HUNK ${REPO_A}`)).toBeVisible();
		expect(screen.queryByRole("button", { name: "Comment File" })).toBeNull();
	});
});
