import { beforeEach, describe, expect, it } from "vitest";
import {
	LOCKED,
	ofReview,
	other,
	otherCommits,
	otherStored,
	otherThread,
	type PickDuringRefresh,
	ReviewedRepo,
	review,
	stored,
	thread,
} from "../../__tests__/helpers/review/reviewed-repo.js";
import { shownContents } from "../../__tests__/helpers/review/shown-contents.js";
import { aReviewId, aThreadId } from "../../__tests__/helpers/review-ids.js";
import {
	contentsOf,
	reviewsRead,
	type StoredReview,
} from "../../__tests__/helpers/stored-reviews.js";
import { ThreadBuilder } from "../../__tests__/helpers/thread-builder.js";
import { ReviewComments } from "./review-comments.svelte.js";

const third: StoredReview = {
	review: { ...other, id: aReviewId("REVIEW03"), title: "Third pass" },
	threads: [
		new ThreadBuilder({
			id: aThreadId("c3"),
			review_id: aReviewId("REVIEW03"),
		}).build(),
	],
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
			review: { ...other, id: aReviewId(`archive-${i}`) },
			threads: [new ThreadBuilder({ id: aThreadId(`thread-${i}`) }).build()],
			commits: [],
		}));

		it("reads two archives at a time and gives the next free turn to the latest pick", async () => {
			repo.holds(stored, ...archives);
			const comments = await repo.open();
			const first = repo.host.holdNextReply(
				"read_review",
				ofReview("archive-0"),
			);
			const second = repo.host.holdNextReply(
				"read_review",
				ofReview("archive-1"),
			);
			const before = repo.host.count("read_review");
			const read = () =>
				repo.host
					.sent("read_review")
					.slice(before)
					.map(({ reviewId }) => reviewId);

			const picks = archives.map((archive) =>
				comments.select(archive.review.id),
			);
			const atFirst = read();
			second.release(contentsOf(archives[1]));
			await picks.at(-1);
			const onceOneAnswered = read();
			first.release(contentsOf(archives[0]));
			await Promise.all(picks);

			expect(atFirst).toEqual(["archive-0", "archive-1"]);
			expect(onceOneAnswered).toEqual(["archive-0", "archive-1", "archive-7"]);
			expect(comments.shownThreads.map(({ id }) => id)).toEqual(["thread-7"]);
		});

		it("reads a review picked twice in a row once", async () => {
			const comments = await repo.open();

			await Promise.all([comments.select(other.id), comments.select(other.id)]);

			expect(
				repo.host.sent("read_review").filter(ofReview(other.id)),
			).toHaveLength(1);
		});
	});

	describe("a pick left before its read answered", () => {
		it("drops the read's failure once the user picks the same review again", async () => {
			const comments = await repo.open();
			const left = repo.host.holdNextReply("read_review", ofReview(other.id));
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
			left.every.release(reviewsRead([stored, otherStored, third], other.id));
			await repo.settle();
			await comments.select(third.review.id);

			left.one.reject(LOCKED);
			await Promise.all([left.picked, left.refreshed]);

			expect(comments.threads).toEqual([otherThread]);
			expect(comments.shownThreads).toEqual(third.threads);
			expect(comments.lastError).toBeNull();
		});
	});

	describe("a pick made during a refresh", () => {
		it("shows a listed review while the refresh is still read", async () => {
			const comments = await repo.open();
			const every = repo.host.holdNextReply("read_reviews");
			const refreshed = comments.refresh();
			await every.entered;

			const picked = comments.select(other.id);
			await repo.settle();
			const meanwhile = shownContents(comments);
			every.release(reviewsRead([stored, otherStored]));
			await Promise.all([refreshed, picked]);

			expect(meanwhile).toEqual(ready(other.id, "c2"));
		});

		it("stays shown when the refresh fails before it is read", async () => {
			const comments = await repo.open();
			const pick = await repo.pickDuringRefresh(comments, other.id);

			pick.every.reject(LOCKED);
			await repo.settle();
			pick.one.release(contentsOf(otherStored));
			await Promise.all([pick.picked, pick.refreshed]);

			expect(comments.shownReview).toEqual(other);
			expect(shownContents(comments)).toEqual(ready(other.id, "c2"));
		});

		it("stays shown when the refresh fails after it is read", async () => {
			const comments = await repo.open();
			const pick = await repo.pickDuringRefresh(comments, other.id);

			pick.one.release(contentsOf(otherStored));
			await pick.picked;
			pick.every.reject(LOCKED);
			await pick.refreshed;

			expect(comments.shownReview).toEqual(other);
			expect(shownContents(comments)).toEqual(ready(other.id, "c2"));
		});

		it("stays shown when the refresh fails and the active review stayed", async () => {
			const comments = await repo.open();
			const every = repo.host.holdNextReply("read_reviews");
			const refreshed = comments.refresh();
			await repo.settle();
			await comments.select(other.id);

			every.reject(LOCKED);
			await refreshed;

			expect(comments.shownReview).toEqual(other);
			expect(comments.shownReadState).toBe("ready");
			expect(comments.shownThreads).toEqual([otherThread]);
		});

		it("stays on the active review when the refresh finds another one active", async () => {
			const comments = await repo.open();
			const every = repo.host.holdNextReply("read_reviews");
			const refreshed = comments.refresh();
			await repo.settle();

			const picked = comments.select(review.id);
			every.release(reviewsRead([stored, otherStored], other.id));
			await Promise.all([refreshed, picked]);

			expect(comments.shownReviewId).toBe(review.id);
			expect(comments.shownReadState).toBe("ready");
			expect(comments.shownThreads).toEqual([thread]);
		});

		it("stays shown when the refresh's list is older than the review", async () => {
			const comments = await repo.open();
			const every = repo.host.holdNextReply("read_reviews");
			const refreshed = comments.refresh();
			await repo.settle();

			const picked = comments.select(other.id);
			every.release(reviewsRead([stored]));
			await Promise.all([refreshed, picked]);

			expect(comments.shownReviewId).toBe(other.id);
		});

		it("reads the list again when the refresh's list lacks the picked review", async () => {
			const comments = await repo.open();
			const every = repo.host.holdNextReply("read_reviews");
			const refreshed = comments.refresh();
			await repo.settle();
			const picked = comments.select(other.id);
			every.release(reviewsRead([stored]));
			await Promise.all([refreshed, picked]);

			await repo.settle();

			expect(comments.shownReview).toEqual(other);
		});

		it("reads the review that was active when the refresh finds another one active", async () => {
			const comments = await repo.openShowing(other.id);
			const every = repo.host.holdNextReply("read_reviews");
			const refreshed = comments.refresh();
			await repo.settle();

			const picked = comments.select(review.id);
			every.release(reviewsRead([stored, otherStored], other.id));
			await Promise.all([refreshed, picked]);

			expect(shownContents(comments)).toEqual(ready(review.id, "c1"));
		});

		describe("of a review the refresh finds active", () => {
			const fresh = { ...otherThread, text: "fresh" };
			const old = {
				...otherStored,
				threads: [{ ...otherThread, text: "old" }],
			};

			let comments: ReviewComments;
			let pick: PickDuringRefresh;

			beforeEach(async () => {
				repo.holds(stored, old);
				comments = await repo.open();
				pick = await repo.pickDuringRefresh(comments, other.id);
			});

			it("is pending until the pick's own read answers", async () => {
				pick.every.release(reviewsRead([stored, old], other.id));
				await repo.settle();
				const meanwhile = comments.shownReadState;
				pick.one.release(contentsOf({ ...otherStored, threads: [fresh] }));
				await Promise.all([pick.picked, pick.refreshed]);

				expect(meanwhile).toBe("pending");
				expect(comments.shownReadState).toBe("ready");
			});

			it("keeps the pick's own read when the refresh finishes before it", async () => {
				pick.every.release(reviewsRead([stored, old], other.id));
				await repo.settle();
				pick.one.release(contentsOf({ ...otherStored, threads: [fresh] }));
				await Promise.all([pick.picked, pick.refreshed]);

				expect(comments.activeReviewId).toBe(other.id);
				expect(comments.shownThreads).toEqual([fresh]);
				expect(comments.threads).toEqual([fresh]);
				expect(comments.commits).toEqual(otherCommits);
			});

			it("keeps the pick's own read when the refresh finishes after it", async () => {
				pick.one.release(contentsOf({ ...otherStored, threads: [fresh] }));
				await pick.picked;
				pick.every.release(reviewsRead([stored, old], other.id));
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
			made.older.release(reviewsRead([stored]));
			await made.refreshed;
			const afterTheOlder = shownContents(comments);
			made.newer.release(reviewsRead([stored, otherStored]));
			await made.picked;

			expect(atOnce).toEqual(pending(other.id));
			expect(afterTheOlder).toEqual(pending(other.id));
			expect(shownContents(comments)).toEqual(ready(other.id, "c2"));
		});

		it("stays pending when the refresh's list fails", async () => {
			repo.holds(stored);
			const comments = await repo.open();
			const made = await repo.createDuringRefresh(comments, otherStored);

			made.older.reject(LOCKED);
			await made.refreshed;
			const afterTheOlder = shownContents(comments);
			made.newer.release(reviewsRead([stored, otherStored]));
			await made.picked;

			expect(afterTheOlder).toEqual(pending(other.id));
			expect(shownContents(comments)).toEqual(ready(other.id, "c2"));
		});

		it.each([
			["still names", [stored, otherStored]],
			["lacks", [stored]],
		])(
			"replaces an earlier pick that the refresh's list %s",
			async (_, olderReviews) => {
				const comments = await repo.openShowing(other.id);
				const made = await repo.createDuringRefresh(comments, third);

				made.older.release(reviewsRead(olderReviews));
				await made.refreshed;
				const afterTheOlder = shownContents(comments);
				made.newer.release(reviewsRead([stored, otherStored, third]));
				await made.picked;

				expect(afterTheOlder).toEqual(pending(third.review.id));
				expect(shownContents(comments)).toEqual(ready(third.review.id, "c3"));
			},
		);
	});
});
