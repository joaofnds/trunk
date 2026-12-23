import { afterEach, expect, it } from "vitest";
import { teardown } from "./harness/index.js";
import { openReviewLinking } from "./harness/review-linking.js";

afterEach(teardown);

it("goes back to the review from a commit its comment links, and forward again", async () => {
	const { app, hash } = await openReviewLinking();
	await app.review.openPanel();
	await app.threads.openCommitLink(hash);
	await expect.poll(() => app.repo.selectedCommitSummary()).toBe("Original");

	app.wayBack.pressMouseBack();
	await expect.poll(() => app.review.panelShown()).toBe(true);
	app.wayBack.pressMouseForward();

	await expect.poll(() => app.review.panelShown()).toBe(false);
	expect(app.repo.selectedCommitSummary()).toBe("Original");
});

it("goes back to the review rather than to a file's history left before it", async () => {
	const { app, hash } = await openReviewLinking();
	await app.fileHistory.pressFromDiff();
	await app.fileHistory.choose("Original");
	await app.fileHistory.version();
	await app.fileHistory.showCommitInGraph("Original");
	await app.review.openPanel();
	await app.threads.openCommitLink(hash);
	await expect.poll(() => app.review.panelShown()).toBe(false);

	app.wayBack.pressMouseBack();

	await expect.poll(() => app.review.panelShown()).toBe(true);
	expect(app.fileHistory.listed()).toBe(false);
});
