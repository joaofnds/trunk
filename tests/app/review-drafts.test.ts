import { afterEach, describe, expect, it } from "vitest";
import { setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";
import {
	ANCHOR,
	createReviewThread,
	TWO_COMMITS,
} from "./histories/commented-change.js";

describe("a comment being written on a commit's diff", () => {
	afterEach(teardown);

	it("retains an unsaved diff comment and its range through hiding and leaving the diff", async () => {
		const app = await setup({ repo: TWO_COMMITS });
		const commit = await createReviewThread(app);
		await app.review.jumpToThread();
		await app.review.commentOnHunk(0);
		await app.review.write("keep this unsaved comment");

		await app.review.hideThreads(
			() => app.review.composerDraft()?.text === "keep this unsaved comment",
		);
		await app.review.openPanel();
		await app.review.showThreads(() => app.review.threads().length === 1);
		await app.review.jumpToThread();

		const restored = await waitFor("the retained diff comment", () =>
			app.review.composerDraft(),
		);
		expect(restored).toEqual({
			text: "keep this unsaved comment",
			range: "Comment on line 3",
		});
		await app.review.submit();
		await app.review.openPanel();
		await waitFor("both submitted threads", () =>
			app.review.threads().length === 2 ? true : null,
		);
		await app.review.copyDoc();
		const doc = await waitFor(
			"the copied review doc",
			() => app.clipboard.text,
		);
		expect(doc).toContain(`${ANCHOR} (${commit}, after): open`);
		expect(doc).toContain("keep this unsaved comment");
	});

	it("names the review a new diff comment lands in", async () => {
		const app = await setup({ repo: TWO_COMMITS });
		await createReviewThread(app);
		const active = await app.review.newReview();
		await app.review.closePanel();

		await app.review.commentOnHunk(0);

		const landing = await waitFor("the composer's landing review", () =>
			app.review.composerLanding(),
		);
		expect(landing).toContain(`Lands in ${active}`);
	});

	it("keeps panel and inline reply drafts separate through hiding and remounting", async () => {
		const app = await setup({ repo: TWO_COMMITS });
		await createReviewThread(app);
		await app.review.writeReply("panel reply in progress");
		await app.review.jumpToThread();
		await app.review.writeReply("inline reply in progress");

		await app.review.hideThreads(() => app.review.threads().length === 0);
		await app.review.openPanel();
		await app.review.showThreads(() => app.review.threads().length === 1);
		const panelReply = await waitFor("the panel reply", () =>
			app.review.replyDraft(),
		);
		expect(panelReply).toBe("panel reply in progress");
		await app.review.submitReply();
		await waitFor("the saved panel reply", () =>
			app.review.replies().includes("panel reply in progress") ? true : null,
		);
		await app.review.jumpToThread();
		const inlineReply = await waitFor("the inline reply", () =>
			app.review.replyDraft(),
		);

		expect(inlineReply).toBe("inline reply in progress");
		await app.review.submitReply();
		const replies = await waitFor("both replies on the original thread", () => {
			const showing = app.review.replies();
			return showing.length === 2 ? showing : null;
		});
		expect(replies).toEqual([
			"panel reply in progress",
			"inline reply in progress",
		]);
	});
});
