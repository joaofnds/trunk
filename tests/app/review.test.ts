import { afterEach, describe, expect, it } from "vitest";
import { setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";
import {
	ANCHOR,
	COMMENT,
	createReviewThread,
	FILE,
	TWO_COMMITS,
} from "./histories/commented-change.js";

describe("a comment left on a commit's diff", () => {
	afterEach(teardown);

	it("becomes a thread the panel offers to resolve", async () => {
		const app = await setup({ repo: TWO_COMMITS });
		await createReviewThread(app);

		expect(app.review.actions()).toEqual([
			"Dismiss",
			"Mark done",
			"Edit comment",
			"Delete comment",
		]);
		expect(app.review.threads()).toEqual([ANCHOR]);
		expect(app.review.states()).toEqual(["open"]);
	});

	it("holds a comment until its batch is sent", async () => {
		const app = await setup({ repo: TWO_COMMITS });
		await app.repo.open();
		await app.repo.selectCommit("Change main");
		await app.repo.openCommitFile(FILE);
		await app.review.commentOnHunk(0);
		await app.review.write(COMMENT);
		await app.review.holdInBatch();
		await app.review.openPanel();
		await waitFor("the held comment's Pending mark", () =>
			app.review.pendingCount() === 1 ? true : null,
		);
		expect(app.review.sendLabel()).toBe("Send 1");

		await app.review.send();

		expect(app.review.pendingCount()).toBe(0);
		expect(app.review.threads()).toEqual([ANCHOR]);
	});

	it("copies a completed thread while the panel shows it", async () => {
		const app = await setup({ repo: TWO_COMMITS });
		await createReviewThread(app);
		await app.review.markDone();
		await waitFor("the thread to reach done", () =>
			app.review.states()[0] === "done" ? true : null,
		);
		await app.review.pickPreset(
			"settled",
			() => app.review.threads().length === 1,
		);

		await app.review.copyDoc();

		const doc = await waitFor(
			"the copied review document",
			() => app.clipboard.text,
		);
		expect(doc).toContain(ANCHOR);
		expect(doc).toContain(COMMENT);
	});

	it("shows every thread again from the header's Show all", async () => {
		const app = await setup({ repo: TWO_COMMITS });
		await createReviewThread(app);
		await app.review.pickPreset(
			"settled",
			() => app.review.threads().length === 0,
		);

		await app.review.showAll();

		await waitFor("the open thread to come back", () =>
			app.review.threads().length === 1 ? true : null,
		);
		expect(app.review.preset()).toBe("all");
	});

	it("leaves nothing to copy when the Settled preset leaves no thread shown", async () => {
		const app = await setup({ repo: TWO_COMMITS });
		await createReviewThread(app);

		await app.review.pickPreset(
			"settled",
			() => app.review.threads().length === 0,
		);

		expect(app.review.copyState()).toBe("disabled");
	});

	it("keeps the panel's threads when review threads are hidden", async () => {
		const app = await setup({ repo: TWO_COMMITS });
		await createReviewThread(app);

		await app.review.hideThreads(() => true);
		await app.settled();

		expect(app.review.threads()).toHaveLength(1);
		expect(app.review.copyState()).toBe("enabled");
	});

	it("shows a picked review's threads while another review is active", async () => {
		const app = await setup({ repo: TWO_COMMITS });
		await createReviewThread(app);
		const first = await waitFor("the first review", () =>
			app.review.activeReviewId(),
		);
		await app.review.newReview();
		await waitFor("the new review's empty panel", () =>
			app.review.threads().length === 0 ? true : null,
		);

		await app.review.showReview(first);

		const threads = await waitFor("the picked review's thread", () => {
			const showing = app.review.threads();
			return showing.length > 0 ? showing : null;
		});
		expect(threads).toEqual([ANCHOR]);
		expect(app.review.readNotice()).toBeNull();
	});
});
