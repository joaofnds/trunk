import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { aReviewId, aThreadId } from "../../__tests__/helpers/review-ids.js";
import {
	aPinnedThread,
	aThread,
} from "../../__tests__/helpers/thread-fixture.js";
import { createReviewSession, reviewJumpFor } from "./review-session.svelte.js";

describe("review document generation", () => {
	let host: RepositoryReadHost;

	beforeEach(() => {
		host = new RepositoryReadHost();
		host.install();
	});

	afterEach(() => host.dispose());

	it("returns the markdown generated for the selected threads", async () => {
		host.seedResponse("generate_review_doc", "# generated markdown");
		const review = createReviewSession();

		const result = await review.generate("/repo", aReviewId("REVIEW01"), [
			aThreadId("t1"),
			aThreadId("t2"),
		]);

		expect(host.requests).toContainEqual({
			cmd: "generate_review_doc",
			args: { path: "/repo", reviewId: "REVIEW01", threadIds: ["t1", "t2"] },
		});
		expect(result).toBe("# generated markdown");
	});

	it("propagates the reason generation failed", async () => {
		const reply = host.holdNextReply("generate_review_doc");
		const review = createReviewSession();

		const result = review.generate("/repo", aReviewId("REVIEW01"), []);
		await reply.entered;
		reply.reject({ code: "no_threads", message: "No threads selected" });

		await expect(result).rejects.toMatchObject({ code: "no_threads" });
	});
});

describe(reviewJumpFor, () => {
	it("targets the lines where the pinned block now starts", () => {
		const thread = aPinnedThread({
			id: "pinned",
			filePath: "src/untouched.ts",
			startLine: 4,
			endLine: 5,
			resolvedStartLine: 9,
		});

		const jump = reviewJumpFor(thread);

		expect(jump).toEqual({
			commitOid: null,
			path: "src/untouched.ts",
			line: 9,
			side: "New",
		});
	});

	it("has no file target for a thread on a whole commit", () => {
		expect(
			reviewJumpFor(aThread({ anchor: null, content_pin: null })),
		).toBeUndefined();
	});
});
