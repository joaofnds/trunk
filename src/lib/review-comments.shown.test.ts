import { beforeEach, describe, expect, it } from "vitest";
import {
	commits,
	LOCKED,
	other,
	otherCommits,
	otherThread,
	type ReviewCommand,
	ReviewedRepo,
	review,
	thread,
} from "../__tests__/helpers/reviewed-repo.js";
import { aThread } from "../__tests__/helpers/thread-fixture.js";
import type { Review, Thread } from "./command-replies";
import type { ReviewCommentsManager } from "./review-comments.svelte.js";

let repo: ReviewedRepo;

beforeEach(() => {
	repo = new ReviewedRepo();
});

describe("createReviewComments — the shown review", () => {
	beforeEach(() => {
		repo.holdsTwoReviews();
	});

	it("follows the active review until another is selected", async () => {
		const manager = await repo.open();

		expect(manager.shownReviewId).toBe(review.id);
		expect(manager.shownThreads.map((t) => t.id)).toEqual(["c1"]);
	});

	it("reads a selected review's threads and commits without moving the active ones", async () => {
		const manager = await repo.open();

		manager.select(other.id);
		await repo.settle();

		expect(manager.shownReview?.title).toBe("Second pass");
		expect(manager.shownThreads.map((t) => t.id)).toEqual(["c2"]);
		expect(manager.shownCommits.map((c) => c.oid)).toEqual(["def"]);
		expect(manager.threads.map((t) => t.id)).toEqual(["c1"]);
		expect(manager.activeReviewId).toBe(review.id);
	});

	it("loads only the chosen review when switching from the active review", async () => {
		const manager = await repo.open();
		const before = repo.host.requests.length;

		await manager.select(other.id);

		expect(manager.shownThreads.map((item) => item.id)).toEqual(["c2"]);
		expect(manager.shownCommits).toEqual(otherCommits);
		const args = { path: "/repo", reviewId: other.id };
		expect(repo.host.requests.slice(before)).toEqual([
			{ cmd: "list_threads", args },
			{ cmd: "list_session_commits", args },
		]);
	});

	it("repairs an ambiguous active thread batch when returning from an archive", async () => {
		repo.answers((cmd, id) =>
			cmd === "list_threads" && id === undefined ? [] : undefined,
		);
		const manager = await aStoreShowing(other.id);
		expect(manager.threadsAuthoritative).toBe(false);
		repo.holdsTwoReviews();

		await manager.select(review.id);

		expect(manager.shownThreads).toEqual([thread]);
		expect(manager.threadsAuthoritative).toBe(true);
	});

	it("bounds a burst of archive reads and spends the next free slot on the latest choice", async () => {
		const archives = Array.from({ length: 8 }, (_, i) => ({
			...other,
			id: `archive-${i}`,
		}));
		repo.holds({ list_reviews: [review, ...archives] });
		const manager = await repo.open();
		const held = new Map<unknown, PromiseWithResolvers<Thread[]>>();
		repo.answers((cmd, id) => {
			if (cmd !== "list_threads" || id === undefined) return undefined;

			const reply = Promise.withResolvers<Thread[]>();
			held.set(id, reply);
			return reply.promise;
		});

		const picks = archives.map((archive) => manager.select(archive.id));
		const repeated = manager.select("archive-7");
		const atFirst = [...held.keys()];
		held.get("archive-1")?.resolve([]);
		await repo.settle();
		const onceOneAnswered = [...held.keys()];
		held
			.get("archive-7")
			?.resolve([aThread({ id: "latest", review_id: "archive-7" })]);
		await Promise.all([picks.at(-1), repeated]);

		expect(atFirst).toEqual(["archive-0", "archive-1"]);
		expect(onceOneAnswered).toEqual(["archive-0", "archive-1", "archive-7"]);
		expect(manager.shownThreads.map(({ id }) => id)).toEqual(["latest"]);
		held.get("archive-0")?.resolve([]);
		await Promise.all(picks);
	});

	it("retains valid active contents when a superseded archive read fails", async () => {
		const third = { ...other, id: "third" };
		repo.answers((cmd) =>
			cmd === "list_reviews" ? [review, other, third] : undefined,
		);
		const manager = await repo.open();
		const list = Promise.withResolvers<Review[]>();
		const chosen = Promise.withResolvers<Thread[]>();
		repo.answers((cmd, id) => {
			if (cmd === "list_reviews") return list.promise;
			if (cmd === "get_active_review") return other.id;
			if (cmd === "list_threads" && id === other.id) return chosen.promise;
			if (cmd === "list_threads" && id === undefined) return [otherThread];
			if (cmd === "list_threads" && id === third.id)
				return [aThread({ id: "c3", review_id: third.id })];
		});
		const refresh = manager.refresh();
		await repo.settle();
		const obsolete = manager.select(other.id);
		list.resolve([review, other, third]);
		await repo.settle();
		await manager.select(third.id);
		chosen.reject(new Error("obsolete read failed"));
		await Promise.all([obsolete, refresh]);

		expect(manager.threads).toEqual([otherThread]);
		expect(manager.shownThreads.map((t) => t.id)).toEqual(["c3"]);
		expect(manager.lastError).toBeNull();
	});

	it.each<[string, (fail: () => void) => void]>([
		["before", (fail) => fail()],
		["after", () => {}],
	])(
		"shows the newer explicit pick when an older listing fails %s its details arrive",
		async (_, settleListFirst) => {
			const manager = await repo.open();
			const listing = Promise.withResolvers<Review[]>();
			const chosen = Promise.withResolvers<Thread[]>();
			repo.answers((cmd, id) => {
				if (cmd === "get_active_review") return other.id;
				if (cmd === "list_reviews") return listing.promise;
				if (cmd === "list_threads" && id === other.id) return chosen.promise;
			});
			const refresh = manager.refresh();
			await repo.settle();
			const selection = manager.select(other.id);
			const failList = () => listing.reject(new Error("list unavailable"));
			settleListFirst(failList);
			await repo.settle();
			chosen.resolve([otherThread]);
			await selection;
			failList();
			await refresh;

			expect(manager.shownReadState).toBe("ready");
			expect(manager.shownThreads).toEqual([otherThread]);
			expect(manager.shownReview?.id).toBe(other.id);
		},
	);

	it("opens a listed review while an unrelated active thread read is outstanding", async () => {
		const manager = await repo.open();
		const activeThreads = repo.host.holdNextReply(
			"list_threads",
			({ reviewId }) => reviewId === undefined,
		);
		const refreshing = manager.refresh();
		await activeThreads.entered;

		const picked = manager.select(other.id);
		await repo.settle();

		expect(manager.shownReadState).toBe("ready");
		expect(manager.shownThreads).toEqual([otherThread]);
		activeThreads.release([thread]);
		await Promise.all([refreshing, picked]);
	});

	it.each<[string, (answer: () => void) => void]>([
		["before", (answer) => answer()],
		["after", () => {}],
	])(
		"keeps the fresh archive read when an older refresh makes it active %s the picked reply",
		async (_, settleListFirst) => {
			const manager = await repo.open();
			const list = Promise.withResolvers<Review[]>();
			const chosenThreads = Promise.withResolvers<Thread[]>();
			repo.answers((cmd, id) => {
				if (cmd === "list_reviews") return list.promise;
				if (cmd === "get_active_review") return other.id;
				if (cmd === "list_threads")
					return id === other.id
						? chosenThreads.promise
						: [{ ...otherThread, text: "old" }];
				if (cmd === "list_session_commits" && !id) return commits;
			});
			const refresh = manager.refresh();
			await repo.settle();
			const selection = manager.select(other.id);
			const answerList = () => list.resolve([review, other]);
			settleListFirst(answerList);
			await repo.settle();
			chosenThreads.resolve([{ ...otherThread, text: "fresh" }]);
			await selection;
			answerList();
			await refresh;

			expect(manager.shownThreads.map((t) => t.text)).toEqual(["fresh"]);
			expect(manager.threads.map((t) => t.text)).toEqual(["fresh"]);
			expect(manager.activeReviewId).toBe(other.id);
			expect(manager.commits).toEqual(otherCommits);
		},
	);

	it("keeps the last review list when a listing begun before selection fails", async () => {
		const manager = await repo.open();
		const list = Promise.withResolvers<Review[]>();
		repo.answers((cmd) => (cmd === "list_reviews" ? list.promise : undefined));
		const refresh = manager.refresh();
		await repo.settle();
		await manager.select(other.id);
		list.reject(new Error("busy"));
		await refresh;

		expect(manager.shownReview?.title).toBe(other.title);
		expect(manager.shownThreads).toEqual([otherThread]);
		expect(manager.shownReadState).toBe("ready");
	});

	it("revalidates the last known review list before opening a pick after a failed listing", async () => {
		const manager = await repo.open();
		repo.refuses("list_reviews", new Error("busy"));
		await manager.refresh();
		repo.holds({});

		await manager.select(other.id);

		expect(manager.shownReviewId).toBe(review.id);
		expect(manager.shownReadState).toBe("ready");
		expect(manager.reviews).toEqual([review]);
	});

	it("recovers the active pointer and its store subscription on a pick after canonical lookup failed", async () => {
		repo.refuses("canonical_repo_path", new Error("busy"));
		const manager = await repo.open();
		await repo.reviewsChanged("/repo");
		repo.answers((cmd) => {
			if (cmd === "canonical_repo_path") return "/repo";
			if (cmd === "get_active_review") return other.id;
			if (cmd === "list_threads") return [otherThread];
		});

		await manager.select(other.id);
		expect(manager.activeReviewId).toBe(other.id);
		expect(manager.shownThreads).toEqual([otherThread]);
		const prior = manager.revision;
		await repo.reviewsChanged("/repo");
		await repo.settle();
		expect(manager.revision).toBeGreaterThan(prior);
	});

	it("revalidates the panel when the displayed archive is chosen again", async () => {
		const manager = await aStoreShowing(other.id);
		const prior = manager.revision;

		await manager.select(other.id);

		expect(manager.revision).toBeGreaterThan(prior);
		expect(manager.revisionScope).toBe("full");
	});

	it("keeps the review picked while a refresh moves the active pointer elsewhere", async () => {
		const manager = await repo.open();
		const nextActive = Promise.withResolvers<string>();
		repo.answers((cmd) =>
			cmd === "get_active_review" ? nextActive.promise : undefined,
		);
		const refreshing = manager.refresh();
		await repo.settle();

		const picked = manager.select(review.id);
		nextActive.resolve(other.id);
		await Promise.all([refreshing, picked]);

		expect(manager.shownReviewId).toBe(review.id);
		expect(manager.shownReadState).toBe("ready");
		expect(manager.shownThreads.map((item) => item.id)).toEqual(["c1"]);
	});

	it("ignores a superseded archive failure after leaving and returning to the same review", async () => {
		const manager = await repo.open();
		const oldThreads = repo.host.holdNextReply(
			"list_threads",
			({ reviewId }) => reviewId === other.id,
		);
		const firstPick = manager.select(other.id);
		await manager.select(review.id);
		await manager.select(other.id);
		oldThreads.reject("obsolete read");
		await firstPick;

		expect(manager.shownThreads.map((item) => item.id)).toEqual(["c2"]);
		expect(manager.lastError).toBeNull();
	});

	/**
	 * Holds every later read of REVIEW02's threads. Each settle answers the
	 * oldest read still held, so the test flushes until the store has asked.
	 */
	function holdOtherThreads() {
		const asked: PromiseWithResolvers<Thread[]>[] = [];
		repo.answers((cmd, reviewId) => {
			if (reviewId !== other.id || cmd !== "list_threads") return undefined;

			const read = Promise.withResolvers<Thread[]>();
			asked.push(read);
			return read.promise;
		});
		function oldest() {
			const read = asked.shift();
			if (!read)
				throw new Error("the store has not asked for REVIEW02's threads");
			return read;
		}
		return {
			resolve(threads: Thread[]) {
				oldest().resolve(threads);
			},
			reject(reason: unknown) {
				oldest().reject(reason);
			},
		};
	}

	async function aStoreShowing(reviewId: string) {
		const manager = await repo.open();
		await manager.select(reviewId);
		return manager;
	}

	describe("shownReadState", () => {
		it("is pending while a picked review's threads are read", async () => {
			const manager = await repo.open();
			holdOtherThreads();

			manager.select(other.id);
			await repo.settle();

			expect(manager.shownReadState).toBe("pending");
		});

		it("is ready with the picked review's threads once they are read", async () => {
			const manager = await repo.open();
			const read = holdOtherThreads();

			const picked = manager.select(other.id);
			await repo.settle();
			read.resolve([otherThread]);
			await picked;

			expect(manager.shownReadState).toBe("ready");
			expect(manager.shownThreads.map((t) => t.id)).toEqual(["c2"]);
		});

		it.each([
			["picked again", (m: ReviewCommentsManager) => m.select(other.id)],
			["refreshed", (m: ReviewCommentsManager) => m.refresh()],
		])(
			"stays ready with the previous threads while a loaded pick is %s",
			async (_, reread) => {
				const manager = await aStoreShowing(other.id);
				holdOtherThreads();

				reread(manager);
				await repo.settle();

				expect(manager.shownReadState).toBe("ready");
				expect(manager.shownThreads.map((t) => t.id)).toEqual(["c2"]);
			},
		);

		describe("when the read fails", () => {
			function failOtherCommits() {
				repo.answers((cmd, reviewId) =>
					reviewId === other.id && cmd === "list_session_commits"
						? Promise.reject(LOCKED)
						: undefined,
				);
			}

			it("is failed when the picked review's threads cannot be read", async () => {
				const manager = await repo.open();
				const read = holdOtherThreads();

				const picked = manager.select(other.id);
				await repo.settle();
				read.reject(LOCKED);
				await picked;

				expect(manager.shownReadState).toBe("failed");
				expect(manager.lastError).toBe("database is locked");
			});

			it("is failed when only the picked review's commits cannot be read", async () => {
				failOtherCommits();

				const manager = await aStoreShowing(other.id);

				expect(manager.shownReadState).toBe("failed");
			});

			it("draws none of a failed pick's threads that did arrive", async () => {
				failOtherCommits();

				const manager = await aStoreShowing(other.id);

				expect(manager.shownThreads).toEqual([]);
			});

			it("is failed when a loaded pick's threads cannot be read again", async () => {
				const manager = await aStoreShowing(other.id);
				const read = holdOtherThreads();

				const reread = manager.refresh();
				await repo.settle();
				read.reject(LOCKED);
				await reread;

				expect(manager.shownReadState).toBe("failed");
			});

			it("is failed when the review list cannot be read after a pick", async () => {
				const manager = await aStoreShowing(other.id);
				repo.refuses("list_reviews", LOCKED);

				await manager.refresh();

				expect(manager.shownReadState).toBe("failed");
			});

			/** A store showing REVIEW02 after its threads failed to read, with the next read held. */
			async function aStoreAfterAFailedPick() {
				const manager = await repo.open();
				const read = holdOtherThreads();
				const picked = manager.select(other.id);
				await repo.settle();
				read.reject(LOCKED);
				await picked;
				return { manager, read };
			}

			it.each([
				["picked again", (m: ReviewCommentsManager) => m.select(other.id)],
				["refreshed", (m: ReviewCommentsManager) => m.refresh()],
			])("is pending again while it is %s", async (_, reread) => {
				const { manager } = await aStoreAfterAFailedPick();

				reread(manager);
				await repo.settle();

				expect(manager.lastError).toBe("database is locked");
				expect(manager.shownReadState).toBe("pending");
			});

			it("is pending from the start of a retry, before the picked review is read", async () => {
				const { manager } = await aStoreAfterAFailedPick();
				repo.answers((cmd) =>
					cmd === "list_reviews" ? new Promise<Review[]>(() => {}) : undefined,
				);

				manager.refresh();
				await repo.settle();

				expect(manager.shownReadState).toBe("pending");
			});

			it.each([
				["picked again", (m: ReviewCommentsManager) => m.select(other.id)],
				["refreshed", (m: ReviewCommentsManager) => m.refresh()],
			])("is ready with the threads once it is %s", async (_, reread) => {
				const { manager, read } = await aStoreAfterAFailedPick();

				const retried = reread(manager);
				await repo.settle();
				read.resolve([otherThread]);
				await retried;

				expect(manager.shownReadState).toBe("ready");
				expect(manager.shownThreads.map((t) => t.id)).toEqual(["c2"]);
			});
		});
	});

	describe("diffThreads", () => {
		/** Fails the active review's read of cmd; a picked review's reads answer. */
		function failActiveRead(cmd: ReviewCommand) {
			repo.answers((c, reviewId) =>
				reviewId === undefined && c === cmd
					? Promise.reject(LOCKED)
					: undefined,
			);
		}

		it("are a picked review's threads once they are read", async () => {
			const manager = await aStoreShowing(other.id);

			expect(manager.diffThreads.map((t) => t.id)).toEqual(["c2"]);
		});

		it.each(["list_session_commits", "list_reviews"] as const)(
			"keep the active review's threads when its %s read fails",
			async (cmd) => {
				const manager = await repo.open();
				failActiveRead(cmd);

				await manager.refresh();

				expect(manager.shownReadState).toBe("failed");
				expect(manager.diffThreads.map((t) => t.id)).toEqual(["c1"]);
			},
		);

		it("are empty while a failed review list hides a pick", async () => {
			const manager = await aStoreShowing(other.id);
			repo.refuses("list_reviews", LOCKED);

			await manager.refresh();

			expect(manager.diffThreads).toEqual([]);
		});

		it("are the active review's once a deleted pick falls back to it", async () => {
			const manager = await aStoreShowing(other.id);

			repo.holds({});
			await manager.refresh();

			expect(manager.diffThreads.map((t) => t.id)).toEqual(["c1"]);
		});

		it.each(["list_session_commits", "list_reviews"] as const)(
			"keep the active review's threads when its %s read fails after a deleted pick",
			async (cmd) => {
				const manager = await aStoreShowing(other.id);
				repo.holds({});
				await manager.refresh();
				failActiveRead(cmd);

				await manager.refresh();

				expect(manager.shownReadState).toBe("failed");
				expect(manager.diffThreads.map((t) => t.id)).toEqual(["c1"]);
			},
		);

		it("keep the active review's threads when its commits read fails after it is picked back", async () => {
			const manager = await aStoreShowing(other.id);
			await manager.select(review.id);
			failActiveRead("list_session_commits");

			await manager.refresh();

			expect(manager.shownReadState).toBe("failed");
			expect(manager.diffThreads.map((t) => t.id)).toEqual(["c1"]);
		});

		it.each([
			[
				"successful",
				() => {},
				(read: PromiseWithResolvers<Review[]>) => read.resolve([review]),
			],
			[
				"failed active commit read",
				() => failActiveRead("list_session_commits"),
				(read: PromiseWithResolvers<Review[]>) => read.resolve([review]),
			],
			[
				"failed review list",
				() => {},
				(read: PromiseWithResolvers<Review[]>) => read.reject(LOCKED),
			],
		])(
			"shows a newly made review as pending through an older %s",
			async (_, arrangeOlderRead, settleOlderList) => {
				repo.holds({});
				const manager = await repo.open();
				const olderList = Promise.withResolvers<Review[]>();
				arrangeOlderRead();
				repo.answers((cmd) =>
					cmd === "list_reviews" ? olderList.promise : undefined,
				);
				const reading = manager.refresh();
				await repo.settle();

				// Creation makes REVIEW02 active before select() records the new pick.
				const newerList = Promise.withResolvers<Review[]>();
				repo.holds({
					get_active_review: other.id,
					list_threads: [otherThread],
					list_session_commits: otherCommits,
				});
				repo.answers((cmd) =>
					cmd === "list_reviews" ? newerList.promise : undefined,
				);
				const picked = manager.select(other.id);

				expect(manager.shownReviewId).toBe(other.id);
				expect(manager.shownReadState).toBe("pending");
				expect(manager.diffThreads).toEqual([]);
				settleOlderList(olderList);
				await reading;

				expect(manager.shownReviewId).toBe(other.id);
				expect(manager.shownReview).toBeNull();
				expect(manager.shownReadState).toBe("pending");
				expect(manager.shownThreads).toEqual([]);
				expect(manager.diffThreads).toEqual([]);
				newerList.resolve([review, other]);
				await picked;

				expect(manager.shownReviewId).toBe(other.id);
				expect(manager.shownReadState).toBe("ready");
				expect(manager.diffThreads.map((t) => t.id)).toEqual(["c2"]);
			},
		);
	});

	it("falls back to the active review when the selected one is gone", async () => {
		const manager = await repo.open();
		manager.select(other.id);
		await repo.settle();

		repo.holds({});
		await manager.refresh();

		expect(manager.shownReviewId).toBe(review.id);
		expect(manager.shownThreads.map((t) => t.id)).toEqual(["c1"]);
	});

	it("keeps a pick made while an older review list is still being read", async () => {
		const manager = await repo.open();
		const olderList = Promise.withResolvers<Review[]>();
		repo.answers((cmd) =>
			cmd === "list_reviews" ? olderList.promise : undefined,
		);
		const reading = manager.refresh();
		await repo.settle();
		repo.answers((cmd) =>
			cmd === "list_reviews" ? [review, other] : undefined,
		);

		const picked = manager.select(other.id);
		olderList.resolve([review]);
		await reading;
		await picked;

		expect(manager.shownReviewId).toBe(other.id);
	});

	it.each([
		["still contains", [review, other]],
		["omits", [review]],
	])(
		"keeps a newer pick when an older list %s the prior pick",
		async (_, olderReviews) => {
			const manager = await aStoreShowing(other.id);
			const olderList = Promise.withResolvers<Review[]>();
			repo.answers((cmd) =>
				cmd === "list_reviews" ? olderList.promise : undefined,
			);
			const reading = manager.refresh();
			await repo.settle();

			const newest = { ...other, id: "REVIEW03", title: "Third pass" };
			const newestThread = aThread({ id: "c3", review_id: newest.id });
			const newerList = Promise.withResolvers<Review[]>();
			repo.holds({
				get_active_review: newest.id,
				list_threads: [newestThread],
				list_session_commits: otherCommits,
			});
			repo.answers((cmd) =>
				cmd === "list_reviews" ? newerList.promise : undefined,
			);
			const picked = manager.select(newest.id);

			expect(manager.shownReviewId).toBe(newest.id);
			expect(manager.shownReadState).toBe("pending");
			olderList.resolve(olderReviews);
			await reading;

			expect(manager.shownReviewId).toBe(newest.id);
			expect(manager.shownReview).toBeNull();
			expect(manager.shownReadState).toBe("pending");
			expect(manager.shownThreads).toEqual([]);
			expect(manager.diffThreads).toEqual([]);
			newerList.resolve([review, other, newest]);
			await picked;

			expect(manager.shownReviewId).toBe(newest.id);
			expect(manager.shownReadState).toBe("ready");
			expect(manager.diffThreads.map((t) => t.id)).toEqual(["c3"]);
		},
	);
});
