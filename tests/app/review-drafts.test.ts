import { afterEach, describe, expect, it } from "vitest";
import { setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";
import {
	ANCHOR,
	createReviewThread,
	FILE,
	TWO_COMMITS,
} from "./histories/commented-change.js";

describe("a comment being written on a commit's diff", () => {
	afterEach(teardown);

	it("retains an unsaved diff comment and its range through hiding and leaving the diff", async () => {
		const app = await setup({ repo: TWO_COMMITS });
		const commit = await createReviewThread(app);
		await app.threads.jumpToCode();
		await app.composer.commentOnHunk(0);
		await app.composer.write("keep this unsaved comment");

		await app.review.hideThreads(
			() => app.composer.draft()?.text === "keep this unsaved comment",
		);
		await app.review.openPanel();
		await app.review.showThreads(() => app.threads.locations().length === 1);
		await app.threads.jumpToCode();

		const restored = await waitFor("the retained diff comment", () =>
			app.composer.draft(),
		);
		expect(restored).toEqual({
			text: "keep this unsaved comment",
			range: "Comment on line 3",
		});
		await app.composer.submit();
		await app.review.openPanel();
		await waitFor("both submitted threads", () =>
			app.threads.locations().length === 2 ? true : null,
		);
		await app.review.copyDoc();
		const doc = await waitFor(
			"the copied review doc",
			() => app.clipboard.text,
		);
		expect(doc).toContain(`${ANCHOR} (${commit}, after): open`);
		expect(doc).toContain("keep this unsaved comment");
	});

	it("stays open when the review its first comment started becomes known", async () => {
		const app = await setup({ repo: TWO_COMMITS });
		await app.repo.open();
		await app.repo.selectCommit("Change main");
		await app.commitDetail.openFile(FILE);
		await app.settled();
		const showReviews = app.holdCommand("read_reviews");
		await app.composer.commentOnHunk(0);
		await app.composer.write("the first comment");
		await app.composer.submit();
		await waitFor("the first comment's composer to close", () =>
			app.composer.draft() === null ? true : null,
		);
		await app.composer.commentOnHunk(0);
		await app.composer.write("the second comment");

		showReviews();
		await app.settled();

		expect(app.composer.draft()?.text).toBe("the second comment");
		await app.composer.submit();
		await app.review.openPanel();
		await waitFor("both threads in the one review", () =>
			app.threads.locations().length === 2 ? true : null,
		);
	});

	it("names the review a new diff comment lands in", async () => {
		const app = await setup({ repo: TWO_COMMITS });
		await createReviewThread(app);
		const active = await app.review.newReview();
		await app.review.closePanel();

		await app.composer.commentOnHunk(0);

		const landing = await waitFor("the composer's landing review", () =>
			app.composer.landing(),
		);
		expect(landing).toContain(`Lands in ${active}`);
	});

	it("keeps panel and inline reply drafts separate through hiding and remounting", async () => {
		const app = await setup({ repo: TWO_COMMITS });
		await createReviewThread(app);
		await app.threads.writeReply("panel reply in progress");
		await app.threads.jumpToCode();
		await app.threads.writeReply("inline reply in progress");

		await app.review.hideThreads(() => app.threads.locations().length === 0);
		await app.review.openPanel();
		await app.review.showThreads(() => app.threads.locations().length === 1);
		const panelReply = await waitFor("the panel reply", () =>
			app.threads.replyDraft(),
		);
		expect(panelReply).toBe("panel reply in progress");
		await app.threads.submitReply();
		await waitFor("the saved panel reply", () =>
			app.threads.replies().includes("panel reply in progress") ? true : null,
		);
		await app.threads.jumpToCode();
		const inlineReply = await waitFor("the inline reply", () =>
			app.threads.replyDraft(),
		);

		expect(inlineReply).toBe("inline reply in progress");
		await app.threads.submitReply();
		const replies = await waitFor("both replies on the original thread", () => {
			const showing = app.threads.replies();
			return showing.length === 2 ? showing : null;
		});
		expect(replies).toEqual([
			"panel reply in progress",
			"inline reply in progress",
		]);
	});
});
