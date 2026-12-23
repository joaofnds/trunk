import { beforeEach, describe, expect, it } from "vitest";
import {
	commits,
	LOCKED,
	ofReview,
	ofTheActiveReview,
	other,
	otherCommits,
	otherStored,
	otherThread,
	type PickDuringRefresh,
	ReviewedRepo,
	review,
	stored,
	thread,
} from "../../__tests__/helpers/reviewed-repo.js";
import { shownContents } from "../../__tests__/helpers/shown-contents.js";
import type { StoredReview } from "../../__tests__/helpers/stored-reviews.js";
import { aThread } from "../../__tests__/helpers/thread-fixture.js";
import { ReviewComments } from "./review-comments.svelte.js";

const third: StoredReview = {
	review: { ...other, id: "REVIEW03", title: "Third pass" },
	threads: [aThread({ id: "c3", review_id: "REVIEW03" })],
	commits: otherCommits,
};

const pending = (reviewId: string) => ({
	reviewId,
	readState: "pending",
	threads: [],
	diffThreads: [],
});

const ready = (reviewId: string, threadId: string) => ({
	reviewId,
	readState: "ready",
	threads: [threadId],
	diffThreads: [threadId],
});

let repo: ReviewedRepo;

beforeEach(() => {
	repo = new ReviewedRepo();
	repo.holds(stored, otherStored);
});

describe(ReviewComments, () => {
	describe("a burst of picks", () => {
		const archives = Array.from({ length: 8 }, (_, i) => ({
			review: { ...other, id: `archive-${i}` },
			threads: [aThread({ id: `thread-${i}` })],
			commits: [],
		}));

		it("reads two archives at a time and gives the next free turn to the latest pick", async () => {
			repo.holds(stored, ...archives);
			const comments = await repo.open();
			const first = repo.host.holdNextReply(
				"list_threads",
				ofReview("archive-0"),
			);
			const second = repo.host.holdNextReply(
				"list_threads",
				ofReview("archive-1"),
			);
			const before = repo.host.count("list_threads");
			const read = () =>
				repo.host
					.sent("list_threads")
					.slice(before)
					.map(({ reviewId }) => reviewId);

			const picks = archives.map((archive) =>
				comments.select(archive.review.id),
			);
			const atFirst = read();
			second.release([]);
			await picks.at(-1);
			const onceOneAnswered = read();
			first.release([]);
			await Promise.all(picks);

			expect(atFirst).toEqual(["archive-0", "archive-1"]);
			expect(onceOneAnswered).toEqual(["archive-0", "archive-1", "archive-7"]);
			expect(comments.shownThreads.map(({ id }) => id)).toEqual(["thread-7"]);
		});

		it("reads a review picked twice in a row once", async () => {
			const comments = await repo.open();

			await Promise.all([comments.select(other.id), comments.select(other.id)]);

			expect(
				repo.host.sent("list_threads").filter(ofReview(other.id)),
			).toHaveLength(1);
		});
	});

	describe("a pick left before its read answered", () => {
		it("drops the read's failure once the user picks the same review again", async () => {
			const comments = await repo.open();
			const left = repo.host.holdNextReply("list_threads", ofReview(other.id));
			const firstPick = comments.select(other.id);
			await comments.select(review.id);
			await comments.select(other.id);

			left.reject(LOCKED);
			await firstPick;

			expect(comments.shownThreads).toEqual([otherThread]);
			expect(comments.lastError).toBeNull();
		});

		it("drops the read's failure once its review is active and another is picked", async () => {
			repo.holds(stored, otherStored, third);
			const comments = await repo.open();
			const left = await repo.pickDuringRefresh(comments, other.id);
			left.list.release([review, other, third.review]);
			await repo.settle();
			await comments.select(third.review.id);

			left.threads.reject(LOCKED);
			await Promise.all([left.picked, left.refreshed]);

			expect(comments.threads).toEqual([otherThread]);
			expect(comments.shownThreads).toEqual(third.threads);
			expect(comments.lastError).toBeNull();
		});
	});

	describe("a pick made during a refresh", () => {
		it("shows a listed review while the active review's threads are still read", async () => {
			const comments = await repo.open();
			const activeThreads = repo.host.holdNextReply(
				"list_threads",
				ofTheActiveReview,
			);
			const refreshed = comments.refresh();
			await activeThreads.entered;

			const picked = comments.select(other.id);
			await repo.settle();
			const meanwhile = shownContents(comments);
			activeThreads.release([thread]);
			await Promise.all([refreshed, picked]);

			expect(meanwhile).toEqual(ready(other.id, "c2"));
		});

		it("stays shown when the refresh's list fails before its threads are read", async () => {
			const comments = await repo.open();
			const pick = await repo.pickDuringRefresh(comments, other.id);

			pick.list.reject(LOCKED);
			await repo.settle();
			pick.threads.release([otherThread]);
			await Promise.all([pick.picked, pick.refreshed]);

			expect(comments.shownReview).toEqual(other);
			expect(shownContents(comments)).toEqual(ready(other.id, "c2"));
		});

		it("stays shown when the refresh's list fails after its threads are read", async () => {
			const comments = await repo.open();
			const pick = await repo.pickDuringRefresh(comments, other.id);

			pick.threads.release([otherThread]);
			await pick.picked;
			pick.list.reject(LOCKED);
			await pick.refreshed;

			expect(comments.shownReview).toEqual(other);
			expect(shownContents(comments)).toEqual(ready(other.id, "c2"));
		});

		it("stays shown when the refresh's list fails and the active review stayed", async () => {
			const comments = await repo.open();
			const list = repo.host.holdNextReply("list_reviews");
			const refreshed = comments.refresh();
			await repo.settle();
			await comments.select(other.id);

			list.reject(LOCKED);
			await refreshed;

			expect(comments.shownReview).toEqual(other);
			expect(comments.shownReadState).toBe("ready");
			expect(comments.shownThreads).toEqual([otherThread]);
		});

		it("stays on the active review when the refresh finds another one active", async () => {
			const comments = await repo.open();
			const active = repo.host.holdNextReply("get_active_review");
			const refreshed = comments.refresh();
			await repo.settle();

			const picked = comments.select(review.id);
			active.release(other.id);
			await Promise.all([refreshed, picked]);

			expect(comments.shownReviewId).toBe(review.id);
			expect(comments.shownReadState).toBe("ready");
			expect(comments.shownThreads).toEqual([thread]);
		});

		it("stays shown when the refresh's list is older than the review", async () => {
			const comments = await repo.open();
			const list = repo.host.holdNextReply("list_reviews");
			const refreshed = comments.refresh();
			await repo.settle();

			const picked = comments.select(other.id);
			list.release([review]);
			await Promise.all([refreshed, picked]);

			expect(comments.shownReviewId).toBe(other.id);
		});

		it("reads the list again when the refresh's list lacks the picked review", async () => {
			const comments = await repo.open();
			const list = repo.host.holdNextReply("list_reviews");
			const refreshed = comments.refresh();
			await repo.settle();
			const picked = comments.select(other.id);
			list.release([review]);
			await Promise.all([refreshed, picked]);

			await repo.settle();

			expect(comments.shownReview).toEqual(other);
		});

		it("reads the review that was active when the refresh finds another one active", async () => {
			const comments = await repo.openShowing(other.id);
			const active = repo.host.holdNextReply("get_active_review");
			const refreshed = comments.refresh();
			await repo.settle();

			const picked = comments.select(review.id);
			active.release(other.id);
			await Promise.all([refreshed, picked]);

			expect(shownContents(comments)).toEqual(ready(review.id, "c1"));
		});

		describe("of a review the refresh finds active", () => {
			const fresh = { ...otherThread, text: "fresh" };

			let comments: ReviewComments;
			let pick: PickDuringRefresh;

			beforeEach(async () => {
				repo.holds(stored, {
					...otherStored,
					threads: [{ ...otherThread, text: "old" }],
				});
				comments = await repo.open();
				repo.host
					.holdNextReply("list_session_commits", ofTheActiveReview)
					.release(commits);
				pick = await repo.pickDuringRefresh(comments, other.id);
			});

			it("is pending until the pick's own read answers", async () => {
				pick.list.release([review, other]);
				await repo.settle();
				const meanwhile = comments.shownReadState;
				pick.threads.release([fresh]);
				await Promise.all([pick.picked, pick.refreshed]);

				expect(meanwhile).toBe("pending");
				expect(comments.shownReadState).toBe("ready");
			});

			it("keeps the pick's own read when the refresh finishes before it", async () => {
				pick.list.release([review, other]);
				await repo.settle();
				pick.threads.release([fresh]);
				await Promise.all([pick.picked, pick.refreshed]);

				expect(comments.activeReviewId).toBe(other.id);
				expect(comments.shownThreads).toEqual([fresh]);
				expect(comments.threads).toEqual([fresh]);
				expect(comments.commits).toEqual(otherCommits);
			});

			it("keeps the pick's own read when the refresh finishes after it", async () => {
				pick.threads.release([fresh]);
				await pick.picked;
				pick.list.release([review, other]);
				await pick.refreshed;

				expect(comments.activeReviewId).toBe(other.id);
				expect(comments.shownThreads).toEqual([fresh]);
				expect(comments.threads).toEqual([fresh]);
				expect(comments.commits).toEqual(otherCommits);
			});
		});
	});

	describe("a review made and picked during a refresh", () => {
		it("is pending until a later list names it", async () => {
			repo.holds(stored);
			const comments = await repo.open();

			const made = await repo.createDuringRefresh(comments, otherStored);
			const atOnce = shownContents(comments);
			made.olderList.release([review]);
			await made.refreshed;
			const afterTheOlderList = shownContents(comments);
			made.newerList.release([review, other]);
			await made.picked;

			expect(atOnce).toEqual(pending(other.id));
			expect(afterTheOlderList).toEqual(pending(other.id));
			expect(shownContents(comments)).toEqual(ready(other.id, "c2"));
		});

		it("stays pending when the refresh's list fails", async () => {
			repo.holds(stored);
			const comments = await repo.open();
			const made = await repo.createDuringRefresh(comments, otherStored);

			made.olderList.reject(LOCKED);
			await made.refreshed;
			const afterTheOlderList = shownContents(comments);
			made.newerList.release([review, other]);
			await made.picked;

			expect(afterTheOlderList).toEqual(pending(other.id));
			expect(shownContents(comments)).toEqual(ready(other.id, "c2"));
		});

		it("stays pending when the refresh cannot read the active review's commits", async () => {
			repo.holds(stored);
			const comments = await repo.open();
			repo.host.refusesNext("list_session_commits", LOCKED);
			const made = await repo.createDuringRefresh(comments, otherStored);

			made.olderList.release([review]);
			await made.refreshed;
			const afterTheOlderList = shownContents(comments);
			made.newerList.release([review, other]);
			await made.picked;

			expect(afterTheOlderList).toEqual(pending(other.id));
			expect(shownContents(comments)).toEqual(ready(other.id, "c2"));
		});

		it.each([
			["still names", [review, other]],
			["lacks", [review]],
		])(
			"replaces an earlier pick that the refresh's list %s",
			async (_, olderReviews) => {
				const comments = await repo.openShowing(other.id);
				const made = await repo.createDuringRefresh(comments, third);

				made.olderList.release(olderReviews);
				await made.refreshed;
				const afterTheOlderList = shownContents(comments);
				made.newerList.release([review, other, third.review]);
				await made.picked;

				expect(afterTheOlderList).toEqual(pending(third.review.id));
				expect(shownContents(comments)).toEqual(ready(third.review.id, "c3"));
			},
		);
	});
});
