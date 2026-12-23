import { beforeEach, describe, expect, it } from "vitest";
import {
	LOCKED,
	ofReview,
	ofTheActiveReview,
	other,
	otherCommits,
	otherStored,
	otherThread,
	ReviewedRepo,
	review,
	stored,
	thread,
} from "../../__tests__/helpers/reviewed-repo.js";
import { shownContents } from "../../__tests__/helpers/shown-contents.js";
import { ReviewComments } from "./review-comments.svelte.js";

let repo: ReviewedRepo;

beforeEach(() => {
	repo = new ReviewedRepo();
	repo.holds(stored, otherStored);
});

describe(ReviewComments, () => {
	it("shows the active review until another is selected", async () => {
		const comments = await repo.open();

		expect(shownContents(comments)).toEqual({
			reviewId: review.id,
			readState: "ready",
			threads: ["c1"],
			diffThreads: ["c1"],
		});
	});

	describe("select", () => {
		it("shows the picked review's threads and commits", async () => {
			const comments = await repo.open();

			await comments.select(other.id);

			expect(comments.shownReview).toEqual(other);
			expect(comments.shownThreads).toEqual([otherThread]);
			expect(comments.shownCommits).toEqual(otherCommits);
		});

		it("leaves the active review where new comments land", async () => {
			const comments = await repo.open();

			await comments.select(other.id);

			expect(comments.activeReviewId).toBe(review.id);
			expect(comments.threads).toEqual([thread]);
		});

		it("reads only the picked review", async () => {
			const comments = await repo.open();
			const before = repo.host.requests.length;

			await comments.select(other.id);

			const args = { path: "/repo", reviewId: other.id };
			expect(repo.host.requests.slice(before)).toEqual([
				{ cmd: "list_threads", args },
				{ cmd: "list_session_commits", args },
			]);
		});

		it("reads the store again for the review already shown", async () => {
			const comments = await repo.openShowing(other.id);
			const before = comments.revision;

			await comments.select(other.id);

			expect(comments.revision).toBeGreaterThan(before);
			expect(comments.revisionScope).toBe("full");
		});

		it("reads the active review again when its threads were another review's", async () => {
			repo.host.holdNextReply("list_threads", ofTheActiveReview).release([]);
			const comments = await repo.openShowing(other.id);
			const authoritativeBefore = comments.threadsAuthoritative;

			await comments.select(review.id);

			expect(authoritativeBefore).toBe(false);
			expect(comments.threadsAuthoritative).toBe(true);
			expect(comments.shownThreads).toEqual([thread]);
		});

		it("falls back to the active review when a failed listing hid that the picked one is gone", async () => {
			const comments = await repo.open();
			repo.host.refusesNext("list_reviews", LOCKED);
			await comments.refresh();
			repo.holds(stored);

			await comments.select(other.id);

			expect(comments.shownReviewId).toBe(review.id);
			expect(comments.shownReadState).toBe("ready");
			expect(comments.reviews).toEqual([review]);
		});

		describe("when the repository's path could not be read", () => {
			beforeEach(() => {
				repo.host.refusesNext("canonical_repo_path", LOCKED);
			});

			it("catches up with the active review", async () => {
				const comments = await repo.open();
				repo.movesActiveTo(other.id);

				await comments.select(other.id);

				expect(comments.activeReviewId).toBe(other.id);
				expect(comments.shownThreads).toEqual([otherThread]);
			});

			it("hears the store's changes from then on", async () => {
				const comments = await repo.openShowing(other.id);
				const before = comments.revision;

				await repo.reviewsChanged("/repo");
				await repo.settle();

				expect(comments.revision).toBeGreaterThan(before);
			});
		});
	});

	it("falls back to the active review when the selected one is gone", async () => {
		const comments = await repo.openShowing(other.id);
		repo.holds(stored);

		await comments.refresh();

		expect(shownContents(comments)).toEqual({
			reviewId: review.id,
			readState: "ready",
			threads: ["c1"],
			diffThreads: ["c1"],
		});
	});

	describe("shownReadState", () => {
		it("is pending while a picked review's threads are read", async () => {
			const comments = await repo.open();
			repo.host.holdNextReply("list_threads", ofReview(other.id));

			comments.select(other.id);
			await repo.settle();

			expect(comments.shownReadState).toBe("pending");
		});

		it("is ready once the picked review's threads are read", async () => {
			const comments = await repo.open();
			const read = repo.host.holdNextReply("list_threads", ofReview(other.id));
			const picked = comments.select(other.id);
			await repo.settle();

			read.release([otherThread]);
			await picked;

			expect(comments.shownReadState).toBe("ready");
			expect(comments.shownThreads).toEqual([otherThread]);
		});

		it.each([
			["picked again", (shown: ReviewComments) => shown.select(other.id)],
			["refreshed", (shown: ReviewComments) => shown.refresh()],
		])(
			"stays ready with the previous threads while a loaded pick is %s",
			async (_, readAgain) => {
				const comments = await repo.openShowing(other.id);
				repo.host.holdNextReply("list_threads", ofReview(other.id));

				readAgain(comments);
				await repo.settle();

				expect(comments.shownReadState).toBe("ready");
				expect(comments.shownThreads).toEqual([otherThread]);
			},
		);

		describe("when the read fails", () => {
			it("is failed when the picked review's threads cannot be read", async () => {
				const comments = await repo.open();
				repo.host.refusesNext("list_threads", LOCKED, ofReview(other.id));

				await comments.select(other.id);

				expect(comments.shownReadState).toBe("failed");
				expect(comments.lastError).toBe(LOCKED.message);
			});

			it("is failed with no threads when only the picked review's commits cannot be read", async () => {
				repo.host.refusesNext(
					"list_session_commits",
					LOCKED,
					ofReview(other.id),
				);

				const comments = await repo.openShowing(other.id);

				expect(comments.shownReadState).toBe("failed");
				expect(comments.shownThreads).toEqual([]);
			});

			it("is failed when a loaded pick's threads cannot be read again", async () => {
				const comments = await repo.openShowing(other.id);
				repo.host.refusesNext("list_threads", LOCKED, ofReview(other.id));

				await comments.refresh();

				expect(comments.shownReadState).toBe("failed");
			});

			it("is failed when the review list cannot be read after a pick", async () => {
				const comments = await repo.openShowing(other.id);
				repo.host.refusesNext("list_reviews", LOCKED);

				await comments.refresh();

				expect(comments.shownReadState).toBe("failed");
			});
		});

		describe("after a pick that failed", () => {
			let comments: ReviewComments;

			beforeEach(async () => {
				repo.host.refusesNext("list_threads", LOCKED, ofReview(other.id));
				comments = await repo.openShowing(other.id);
			});

			it.each([
				["picked again", () => comments.select(other.id)],
				["refreshed", () => comments.refresh()],
			])("is pending again while it is %s", async (_, readAgain) => {
				repo.host.holdNextReply("list_threads", ofReview(other.id));

				readAgain();
				await repo.settle();

				expect(comments.lastError).toBe(LOCKED.message);
				expect(comments.shownReadState).toBe("pending");
			});

			it("is pending from the start of a retry, before the picked review is read", async () => {
				repo.host.holdNextReply("list_reviews");

				comments.refresh();
				await repo.settle();

				expect(comments.shownReadState).toBe("pending");
			});

			it.each([
				["picked again", () => comments.select(other.id)],
				["refreshed", () => comments.refresh()],
			])("is ready with the threads once it is %s", async (_, readAgain) => {
				await readAgain();

				expect(comments.shownReadState).toBe("ready");
				expect(comments.shownThreads).toEqual([otherThread]);
			});
		});
	});

	describe("diffThreads", () => {
		it("are a picked review's threads once they are read", async () => {
			const comments = await repo.openShowing(other.id);

			expect(comments.diffThreads).toEqual([otherThread]);
		});

		it.each(["list_session_commits", "list_reviews"] as const)(
			"keep the active review's threads when its %s read fails",
			async (command) => {
				const comments = await repo.open();
				repo.host.refusesNext(command, LOCKED);

				await comments.refresh();

				expect(comments.shownReadState).toBe("failed");
				expect(comments.diffThreads).toEqual([thread]);
			},
		);

		it("are empty while a failed review list hides a pick", async () => {
			const comments = await repo.openShowing(other.id);
			repo.host.refusesNext("list_reviews", LOCKED);

			await comments.refresh();

			expect(comments.diffThreads).toEqual([]);
		});

		it.each(["list_session_commits", "list_reviews"] as const)(
			"keep the active review's threads when its %s read fails after a deleted pick",
			async (command) => {
				const comments = await repo.openShowing(other.id);
				repo.holds(stored);
				await comments.refresh();
				repo.host.refusesNext(command, LOCKED);

				await comments.refresh();

				expect(comments.shownReadState).toBe("failed");
				expect(comments.diffThreads).toEqual([thread]);
			},
		);

		it("keep the active review's threads when its commits read fails after it is picked back", async () => {
			const comments = await repo.openShowing(other.id);
			await comments.select(review.id);
			repo.host.refusesNext("list_session_commits", LOCKED);

			await comments.refresh();

			expect(comments.shownReadState).toBe("failed");
			expect(comments.diffThreads).toEqual([thread]);
		});
	});
});
