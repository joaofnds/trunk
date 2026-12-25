import { setImmediate } from "node:timers/promises";
import { beforeEach, describe, expect, it } from "vitest";
import {
	commits,
	LOCKED,
	ReviewedRepo,
	review,
	stored,
	thread,
} from "../../__tests__/helpers/reviewed-repo.js";
import { aSessionCommit } from "../../__tests__/helpers/session-commit-fixture.js";
import { reviewsRead } from "../../__tests__/helpers/stored-reviews.js";
import type { TrunkError } from "../invoke.js";
import { ReviewComments } from "./review-comments.svelte.js";

let repo: ReviewedRepo;

beforeEach(() => {
	repo = new ReviewedRepo();
});

describe(ReviewComments, () => {
	describe("refresh", () => {
		it("populates threads, reviews, the active pointer and snapshots", async () => {
			const comments = await repo.open();

			expect(comments.threads).toHaveLength(1);
			expect(comments.threadsAuthoritative).toBe(true);
			expect(comments.reviews).toHaveLength(1);
			expect(comments.activeReviewId).toBe(review.id);
			expect(comments.snapshots.working_tree_snapshot).toBe("wt1");
		});

		it("accepts an empty batch for an active review with no threads", async () => {
			repo.holds({
				...stored,
				review: { ...review, thread_count: 0 },
				threads: [],
			});

			const comments = await repo.open();

			expect(comments.threads).toHaveLength(0);
			expect(comments.threadsAuthoritative).toBe(true);
		});

		it("exposes the oids of the active review's commits", async () => {
			const comments = await repo.open();

			expect(comments.oids.has("abc")).toBe(true);
		});

		it("leaves a commit only a thread names out of the oids", async () => {
			repo.holds({
				...stored,
				commits: [...commits, aSessionCommit({ oid: "def", picked: false })],
			});

			const comments = await repo.open();

			expect(Array.from(comments.oids)).toEqual(["abc"]);
		});

		it("empties everything for a repo with no reviews at all", async () => {
			repo.holds();

			const comments = await repo.open();

			expect(comments.threads).toHaveLength(0);
			expect(comments.activeReviewId).toBeNull();
			expect(comments.threadsAuthoritative).toBe(true);
			expect(comments.oids.size).toBe(0);
		});

		it("reports a read failure rather than swallowing it", async () => {
			repo.host.refusesNext("read_reviews", LOCKED);

			const comments = await repo.open();

			expect(comments.lastError).toContain("database is locked");
			expect(comments.threadsAuthoritative).toBe(false);
		});

		it.each<TrunkError>([
			{
				code: "machine_not_connected",
				message: "Not connected to delta.",
			},
			{
				code: "connection_ended",
				message: "The connection to delta ended before it answered.",
			},
		])(
			"keeps no failure to show of a read rejected as $code",
			async (rejection) => {
				repo.host.refusesNext("read_reviews", rejection);

				const comments = await repo.open("tailnet://delta/repo");

				expect(comments.lastError).toBeNull();
				expect(comments.threadsAuthoritative).toBe(false);
			},
		);

		describe("shownReadState of the active review", () => {
			it("is ready once the first read lands", async () => {
				const comments = await repo.open();

				expect(comments.shownReadState).toBe("ready");
			});

			it("is pending until the first read lands", async () => {
				repo.host.holdNextReply("read_reviews");

				const comments = await repo.open();

				expect(comments.shownReadState).toBe("pending");
			});

			it("stays ready with its threads while a loaded review is read again", async () => {
				const comments = await repo.open();
				repo.host.holdNextReply("read_reviews");

				void comments.refresh();
				await repo.settle();

				expect(comments.shownReadState).toBe("ready");
				expect(comments.shownThreads.map((t) => t.id)).toEqual(["c1"]);
			});

			it("is failed when the read rejects", async () => {
				repo.host.refusesNext("read_reviews", LOCKED);

				const comments = await repo.open();

				expect(comments.shownReadState).toBe("failed");
			});

			it("keeps what it read before for its other readers when a read fails", async () => {
				const comments = await repo.open();
				repo.host.refusesNext("read_reviews", LOCKED);

				await comments.refresh();

				expect(comments.activeReviewId).toBe(review.id);
				expect(comments.threads.map((t) => t.id)).toEqual(["c1"]);
			});

			it("draws nothing of what it read before when a read fails", async () => {
				const comments = await repo.open();
				repo.host.refusesNext("read_reviews", LOCKED);

				await comments.refresh();

				expect(comments.shownThreads).toEqual([]);
				expect(comments.shownCommits).toEqual([]);
			});

			it("is pending again while a failed read is retried", async () => {
				repo.host.refusesNext("read_reviews", LOCKED);
				const comments = await repo.open();
				repo.host.holdNextReply("read_reviews");

				void comments.refresh();
				await repo.settle();

				expect(comments.shownReadState).toBe("pending");
			});
		});

		it("clears a read failure once a refresh comes back clean", async () => {
			repo.host.refusesNext("read_reviews", LOCKED);
			const comments = await repo.open();
			expect(comments.lastError).not.toBeNull();

			await comments.refresh();

			expect(comments.lastError).toBeNull();
			expect(comments.threadsAuthoritative).toBe(true);
		});
	});

	describe("opening", () => {
		it("recomputes staleness", async () => {
			await repo.open();

			expect(repo.host.sent("refresh_thread_staleness")).toEqual([
				{ path: "/repo" },
			]);
		});
	});

	describe("reviews-changed listener", () => {
		it("refreshes on an event for its own repo", async () => {
			const comments = await repo.open();
			const before = comments.revision;

			await repo.reviewsChanged("/repo");
			await repo.settle();

			expect(comments.revision).toBeGreaterThan(before);
		});

		it("refreshes on a payload-free event, the store poll's shape", async () => {
			// The poll can't know which repo a foreign commit touched, so it
			// announces with no payload and every tab refreshes its own.
			const comments = await repo.open();
			const before = comments.revision;

			await repo.reviewsChanged(null);
			await repo.settle();

			expect(comments.revision).toBeGreaterThan(before);
		});

		it("ignores an event for another repo", async () => {
			const comments = await repo.open();
			const before = comments.revision;

			await repo.reviewsChanged("/somewhere-else");
			await repo.settle();

			expect(comments.revision).toBe(before);
		});

		it("hears its own repo again once a failed canonical-path read succeeds", async () => {
			repo.host.refusesNext("canonical_repo_path", LOCKED);
			const comments = await repo.open();
			await comments.refresh();
			const before = comments.revision;

			await repo.reviewsChanged("/repo");
			await repo.settle();

			expect(comments.revision).toBeGreaterThan(before);
		});

		it("drops every event while the canonical path is still unknown", async () => {
			const reading = repo.host.holdNextReply("canonical_repo_path");
			const comments = await repo.open();
			const before = comments.revision;

			await repo.reviewsChanged("/repo");
			await repo.settle();

			expect(comments.revision).toBe(before);
			reading.release("/repo");
		});
	});

	describe("repo-changed listener", () => {
		it("recomputes staleness when this repo's files change", async () => {
			await repo.open();

			await repo.filesChanged("/repo");
			await repo.settle();

			expect(repo.host.sent("refresh_thread_staleness")).toEqual([
				{ path: "/repo" },
				{ path: "/repo" },
			]);
		});

		it("ignores a change in another repo", async () => {
			await repo.open();

			await repo.filesChanged("/somewhere-else");
			await repo.settle();

			expect(repo.host.count("refresh_thread_staleness")).toBe(1);
		});
	});

	describe("refresh backpressure", () => {
		it("reads the store once more for the changes that arrive during a read", async () => {
			repo.host.answers("refresh_thread_staleness", () => {
				void repo.reviewsChanged("/repo");

				return 0;
			});
			const first = repo.host.holdNextReply("read_reviews");
			const comments = await repo.open();

			await repo.filesChanged("/repo");
			await repo.settle();
			await repo.filesChanged("/repo");
			await repo.settle();
			const readsWhileBusy = repo.host.count("read_reviews");
			first.release(reviewsRead([]));
			await repo.settle();
			await repo.settle();

			expect(comments.threads).toEqual([thread]);
			expect(readsWhileBusy).toBe(1);
			expect(repo.host.count("read_reviews")).toBe(2);
		});

		it("answers a refresh asked for during a read with a later one", async () => {
			const first = repo.host.holdNextReply("read_reviews");
			const comments = await repo.open();

			const later = comments.refresh();
			await setImmediate();
			const readsWhileBusy = repo.host.count("read_reviews");
			first.release(reviewsRead([]));
			await repo.settle();
			await later;

			expect(comments.threads).toEqual([thread]);
			expect(readsWhileBusy).toBe(1);
			expect(repo.host.count("read_reviews")).toBe(2);
		});
	});
});
