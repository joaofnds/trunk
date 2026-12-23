import { setImmediate } from "node:timers/promises";
import { beforeEach, describe, expect, it } from "vitest";
import {
	commits,
	LOCKED,
	ReviewedRepo,
	review,
	thread,
} from "../../__tests__/helpers/reviewed-repo.js";
import { aSessionCommit } from "../../__tests__/helpers/session-commit-fixture.js";
import { ReviewComments } from "./review-comments.svelte.js";

let repo: ReviewedRepo;

beforeEach(() => {
	repo = new ReviewedRepo();
});

describe(ReviewComments, () => {
	describe("refresh", () => {
		it("populates threads, reviews, the active pointer and snapshots", async () => {
			const manager = await repo.open();

			expect(manager.threads).toHaveLength(1);
			expect(manager.threadsAuthoritative).toBe(true);
			expect(manager.reviews).toHaveLength(1);
			expect(manager.activeReviewId).toBe(review.id);
			expect(manager.snapshots.working_tree_snapshot).toBe("wt1");
		});

		it("has nothing to show for a repo with reviews but no threads", async () => {
			repo.holds({ list_threads: [] });

			const manager = await repo.open();

			expect(manager.threads).toEqual([]);
			expect(manager.threadsAuthoritative).toBe(false);
			expect(manager.reviews).toHaveLength(1);
		});

		it("accepts an empty batch for an active review with no threads", async () => {
			repo.holds({
				list_reviews: [{ ...review, thread_count: 0 }],
				list_threads: [],
			});

			const manager = await repo.open();

			expect(manager.threads).toHaveLength(0);
			expect(manager.threadsAuthoritative).toBe(true);
		});

		it("exposes the oids of the active review's commits", async () => {
			const manager = await repo.open();

			expect(manager.oids.has("abc")).toBe(true);
		});

		it("leaves a commit only a thread names out of the oids", async () => {
			repo.holds({
				list_session_commits: [
					...commits,
					aSessionCommit({ oid: "def", picked: false }),
				],
			});

			const manager = await repo.open();

			expect([...manager.oids]).toEqual(["abc"]);
		});

		it("empties everything for a repo with no reviews at all", async () => {
			repo.holds({
				list_reviews: [],
				get_active_review: null,
				list_threads: [],
				list_session_commits: [],
			});

			const manager = await repo.open();

			expect(manager.threads).toHaveLength(0);
			expect(manager.activeReviewId).toBeNull();
			expect(manager.threadsAuthoritative).toBe(true);
			expect(manager.oids.size).toBe(0);
		});

		it("reports a read failure rather than swallowing it", async () => {
			repo.refuses("list_threads", LOCKED);

			const manager = await repo.open();

			expect(manager.lastError).toContain("database is locked");
			expect(manager.threadsAuthoritative).toBe(false);
		});

		it.each([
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
				repo.refuses("list_threads", rejection);

				const manager = await repo.open("tailnet://delta/repo");

				expect(manager.lastError).toBeNull();
				expect(manager.threadsAuthoritative).toBe(false);
			},
		);

		describe("shownReadState of the active review", () => {
			/** Holds every later read of the active review's threads. */
			function holdActiveThreads() {
				repo.answers((cmd, reviewId) =>
					reviewId === undefined && cmd === "list_threads"
						? new Promise(() => {})
						: undefined,
				);
			}

			it("is ready once the first read lands", async () => {
				const manager = await repo.open();

				expect(manager.shownReadState).toBe("ready");
			});

			it("is pending until the first read lands", async () => {
				repo.holds({});
				holdActiveThreads();

				const manager = await repo.open();

				expect(manager.shownReadState).toBe("pending");
			});

			it("stays ready with its threads while a loaded review is read again", async () => {
				const manager = await repo.open();
				holdActiveThreads();

				manager.refresh();
				await repo.settle();

				expect(manager.shownReadState).toBe("ready");
				expect(manager.shownThreads.map((t) => t.id)).toEqual(["c1"]);
			});

			it.each([
				["failed", "list_reviews"],
				["failed", "get_active_review"],
				["failed", "list_threads"],
				["failed", "list_session_commits"],
				["ready", "get_review_snapshots"],
			] as const)("is %s when %s rejects", async (expected, cmd) => {
				repo.refuses(cmd, LOCKED);

				const manager = await repo.open();

				expect(manager.shownReadState).toBe(expected);
			});

			it("keeps the active review's threads for its other readers when a read fails", async () => {
				repo.refuses("list_session_commits", LOCKED);

				const manager = await repo.open();

				expect(manager.threads.map((t) => t.id)).toEqual(["c1"]);
			});

			it("draws none of the threads a failed read did get", async () => {
				repo.refuses("list_session_commits", LOCKED);

				const manager = await repo.open();

				expect(manager.shownThreads).toEqual([]);
			});

			it("draws none of the commits a failed read did get", async () => {
				repo.refuses("list_threads", LOCKED);

				const manager = await repo.open();

				expect(manager.shownCommits).toEqual([]);
			});

			it("is pending again while a failed read is retried", async () => {
				repo.refuses("list_threads", LOCKED);
				const manager = await repo.open();
				repo.holds({});
				holdActiveThreads();

				manager.refresh();
				await repo.settle();

				expect(manager.shownReadState).toBe("pending");
			});
		});

		it("clears a read failure once a refresh comes back clean", async () => {
			repo.refuses("list_threads", LOCKED);
			const manager = await repo.open();
			expect(manager.lastError).not.toBeNull();

			repo.holds({});
			await manager.refresh();

			expect(manager.lastError).toBeNull();
			expect(manager.threadsAuthoritative).toBe(true);
		});

		it("rejects a thread batch that belongs to another active review", async () => {
			repo.holds({
				list_threads: [{ ...thread, review_id: "OTHER_REVIEW" }],
			});

			const manager = await repo.open();

			expect(manager.threads).toHaveLength(0);
			expect(manager.threadsAuthoritative).toBe(false);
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
			const manager = await repo.open();
			const before = manager.revision;

			await repo.reviewsChanged("/repo");
			await repo.settle();

			expect(manager.revision).toBeGreaterThan(before);
		});

		it("refreshes on a payload-free event, the store poll's shape", async () => {
			// The poll can't know which repo a foreign commit touched, so it
			// announces with no payload and every tab refreshes its own.
			const manager = await repo.open();
			const before = manager.revision;

			await repo.reviewsChanged(null);
			await repo.settle();

			expect(manager.revision).toBeGreaterThan(before);
		});

		it("ignores an event for another repo", async () => {
			const manager = await repo.open();
			const before = manager.revision;

			await repo.reviewsChanged("/somewhere-else");
			await repo.settle();

			expect(manager.revision).toBe(before);
		});

		it("hears its own repo again once a failed canonical-path read succeeds", async () => {
			repo.host.refusesNext("canonical_repo_path", LOCKED);
			const manager = await repo.open();
			await manager.refresh();
			const before = manager.revision;

			await repo.reviewsChanged("/repo");
			await repo.settle();

			expect(manager.revision).toBeGreaterThan(before);
		});

		it("drops every event while the canonical path is still unknown", async () => {
			const reading = repo.host.holdNextReply("canonical_repo_path");
			const manager = await repo.open();
			const before = manager.revision;

			await repo.reviewsChanged("/repo");
			await repo.settle();

			expect(manager.revision).toBe(before);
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
		it("reads the threads once more for the changes that arrive during a read", async () => {
			repo.answers((cmd) => {
				if (cmd !== "refresh_thread_staleness") return undefined;

				void repo.reviewsChanged("/repo");
				return 0;
			});
			const first = repo.host.holdNextReply("list_threads");
			const manager = await repo.open();

			await repo.filesChanged("/repo");
			await repo.settle();
			await repo.filesChanged("/repo");
			await repo.settle();
			const readsWhileBusy = repo.host.count("list_threads");
			first.release([]);
			await repo.settle();
			await repo.settle();

			expect(manager.threads).toEqual([thread]);
			expect(readsWhileBusy).toBe(1);
			expect(repo.host.count("list_threads")).toBe(2);
		});

		it("answers a refresh asked for during a read with a later one", async () => {
			const first = repo.host.holdNextReply("list_threads");
			const manager = await repo.open();

			const later = manager.refresh();
			await setImmediate();
			const readsWhileBusy = repo.host.count("list_threads");
			first.release([]);
			await repo.settle();
			await later;

			expect(manager.threads).toEqual([thread]);
			expect(readsWhileBusy).toBe(1);
			expect(repo.host.count("list_threads")).toBe(2);
		});
	});
});
