import { afterEach, beforeEach, describe, expect, it } from "vitest";
import type { AppDriver } from "./drivers/index.js";
import { setup, teardown } from "./harness/index.js";
import {
	COMMIT,
	COMMITTED,
	commentOnCommit,
	commentOnStaged,
	commentOnUnstaged,
	DIRECTORY,
	REPOSITORY,
	STAGED,
	settleThreads,
	UNSTAGED,
} from "./histories/settled-comments.js";

describe("the badges of settled threads", () => {
	let app: AppDriver;
	beforeEach(async () => {
		app = await setup({ repo: REPOSITORY });
		await app.repo.open();
	});
	afterEach(teardown);

	describe("with a comment on a commit and one on the working tree", () => {
		beforeEach(async () => {
			await commentOnUnstaged(app);
			await commentOnCommit(app);
			await settleThreads(app, [UNSTAGED, COMMITTED]);
		});

		it("count each on its own graph row", () => {
			expect(app.repo.workingTreeCommentBadge()).toEqual({
				count: 1,
				tone: "dismissed",
			});
			expect(app.repo.commitCommentBadge(COMMIT)).toEqual({
				count: 1,
				tone: "dismissed",
			});
		});

		it("count both on the Review button", () => {
			expect(app.review.reviewBadgeCount()).toBe(2);
			expect(app.review.reviewBadgeTone()).toBe("dismissed");
		});

		it("leave the graph and stay on the Review button while threads are hidden", async () => {
			await app.review.hideThreads(() => true);
			await app.settled();

			expect(app.repo.workingTreeCommentBadge()).toBeNull();
			expect(app.repo.commitCommentBadge(COMMIT)).toBeNull();
			expect(app.review.reviewBadgeCount()).toBe(2);
		});

		it("come back to the graph when threads are shown again", async () => {
			await app.review.hideThreads(() => true);

			await app.review.showThreads(() => true);
			await app.settled();

			expect(app.repo.workingTreeCommentBadge()?.count).toBe(1);
			expect(app.repo.commitCommentBadge(COMMIT)?.count).toBe(1);
		});
	});

	describe("with a comment on a commit's file", () => {
		beforeEach(async () => {
			await commentOnCommit(app);
			await settleThreads(app, [COMMITTED]);
		});

		it("count it on the file's row", () => {
			expect(app.commitDetail.fileCommentBadge(COMMITTED)).toEqual({
				count: 1,
				tone: "dismissed",
			});
		});

		it("count it on the toolbar of the file's diff", async () => {
			await app.commitDetail.openFile(COMMITTED);
			await app.settled();

			expect(app.review.viewBadgeCount()).toBe(1);
			expect(app.review.viewBadgeTone()).toBe("dismissed");
		});

		it("leave the toolbar of the file's diff while threads are hidden", async () => {
			await app.commitDetail.openFile(COMMITTED);

			await app.review.hideThreads(() => true);
			await app.settled();

			expect(app.review.viewBadgeCount()).toBeNull();
		});
	});

	describe("with a comment on a staged file and one on an unstaged file", () => {
		beforeEach(async () => {
			await commentOnStaged(app);
			await commentOnUnstaged(app);
			await settleThreads(app, [STAGED, UNSTAGED]);
			await app.staging.open();
			await app.staging.switchToTreeView();
			await app.staging.collapseDirectories();
			await app.settled();
		});

		it("count one on the staged file and one on the unstaged file's closed folder", () => {
			expect(app.staging.stagedFileCommentBadge(STAGED)).toEqual({
				count: 1,
				tone: "dismissed",
			});
			expect(app.staging.unstagedDirectoryCommentBadge(DIRECTORY)).toEqual({
				count: 1,
				tone: "dismissed",
			});
		});

		it("leave both lists while threads are hidden", async () => {
			await app.review.hideThreads(() => true);
			await app.settled();

			expect(app.staging.stagedFileCommentBadge(STAGED)).toBeNull();
			expect(app.staging.unstagedDirectoryCommentBadge(DIRECTORY)).toBeNull();
		});
	});
});
