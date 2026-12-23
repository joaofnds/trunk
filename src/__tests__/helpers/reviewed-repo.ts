import { setImmediate } from "node:timers/promises";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import type { Review, SessionCommit, Thread } from "../../lib/command-replies";
import type { ReviewComments } from "../../lib/review/review-comments.svelte.js";
import type { HeldReply } from "./next-replies.js";
import { openReviewComments } from "./open-review-comments.js";
import { RepositoryReadHost } from "./repository-read-host.js";
import { aReview } from "./review-fixture.js";
import { aSessionCommit } from "./session-commit-fixture.js";
import { type StoredReview, StoredReviews } from "./stored-reviews.js";
import { aThread } from "./thread-fixture.js";

const PATH = "/repo";

export const review: Review = aReview({
	id: "REVIEW01",
	thread_count: 1,
	unresolved_count: 1,
});
export const thread: Thread = aThread({
	id: "c1",
	review_id: review.id,
	text: "looks good",
	anchor: {
		commit_oid: "abc",
		file_path: "src/foo.ts",
		source: "Diff",
		side: "New",
		start_line: 10,
		end_line: 10,
	},
	commit_oid: "abc",
});
export const commits: SessionCommit[] = [
	aSessionCommit({ oid: "abc", short_oid: "abc", summary: "one" }),
];
export const stored: StoredReview = { review, threads: [thread], commits };

export const other: Review = {
	...review,
	id: "REVIEW02",
	title: "Second pass",
};
export const otherThread = aThread({ id: "c2", review_id: other.id });
export const otherCommits: SessionCommit[] = [
	aSessionCommit({ oid: "def", short_oid: "def", summary: "two" }),
];
export const otherStored: StoredReview = {
	review: other,
	threads: [otherThread],
	commits: otherCommits,
};

export const LOCKED = {
	code: "store",
	message: "database is locked",
} as const;

/** Matches a read that names the review `id`. */
export function ofReview(id: string) {
	return ({ reviewId }: Record<string, unknown>) => reviewId === id;
}

/** Matches a read of the active review, which names none. */
export function ofTheActiveReview({ reviewId }: Record<string, unknown>) {
	return reviewId === undefined;
}

/** A refresh still waiting for its list when the user picked a review. */
export interface PickDuringRefresh {
	readonly list: HeldReply;
	/** The threads of the picked review. */
	readonly threads: HeldReply;
	readonly refreshed: Promise<void>;
	readonly picked: Promise<void>;
}

/** A refresh still waiting for its list when a review was made and picked. */
interface CreationDuringRefresh {
	readonly olderList: HeldReply;
	readonly newerList: HeldReply;
	readonly refreshed: Promise<void>;
	readonly picked: Promise<void>;
}

/** The repository at `/repo` and the reviews its store holds: one, holding one
 *  thread, until a test says otherwise. */
export class ReviewedRepo {
	readonly host = RepositoryReadHost.untilTestEnds();
	readonly #scheduler = new FakeScheduler();
	readonly #store = new StoredReviews(this.host);
	#held: readonly StoredReview[] = [];

	constructor() {
		this.host.seedResponse("get_review_snapshots", {
			working_tree_snapshot: "wt1",
			index_snapshot: null,
		});
		this.host.seedResponse("refresh_thread_staleness", 0);
		this.host.seedResponse("refresh_thread_ref_staleness", 0);
		this.holds(stored);
	}

	/** Holds `reviews` in place of what it held, the first of them active. */
	holds(...reviews: readonly StoredReview[]): void {
		this.#held = reviews;
		this.#store.hold(PATH, reviews, reviews.at(0)?.review.id ?? null);
	}

	/** Makes the review `id` active without telling the window. */
	movesActiveTo(id: string): void {
		this.#store.hold(PATH, this.#held, id);
	}

	/** Opens the repository's reviews and reads them. */
	async open(path = PATH): Promise<ReviewComments> {
		const comments = openReviewComments(path, this.#scheduler);
		await this.settle();

		return comments;
	}

	/** Opens the repository's reviews and picks the review `id`. */
	async openShowing(id: string): Promise<ReviewComments> {
		const comments = await this.open();
		await comments.select(id);

		return comments;
	}

	/** Picks the review `id`, which another window made active, while a refresh
	 *  waits for its list. */
	async pickDuringRefresh(
		comments: ReviewComments,
		id: string,
	): Promise<PickDuringRefresh> {
		this.movesActiveTo(id);
		const list = this.host.holdNextReply("list_reviews");
		const threads = this.host.holdNextReply("list_threads", ofReview(id));
		const refreshed = comments.refresh();
		await this.settle();

		return { list, threads, refreshed, picked: comments.select(id) };
	}

	/** Makes `created`, which becomes active, and picks it while a refresh waits
	 *  for its list. */
	async createDuringRefresh(
		comments: ReviewComments,
		created: StoredReview,
	): Promise<CreationDuringRefresh> {
		const olderList = this.host.holdNextReply("list_reviews");
		const newerList = this.host.holdNextReply("list_reviews");
		const refreshed = comments.refresh();
		await this.settle();
		this.holds(created, ...this.#held);

		return {
			olderList,
			newerList,
			refreshed,
			picked: comments.select(created.review.id),
		};
	}

	/** Fires what is waiting on the clock and lets the answers on their way land. */
	async settle(): Promise<void> {
		this.#scheduler.flush();
		await setImmediate();
	}

	async reviewsChanged(repo: string | null): Promise<void> {
		await this.host.emit("reviews-changed", repo);
	}

	async filesChanged(repo: string): Promise<void> {
		await this.host.emitRepoChanged({ repo, paths: [] });
	}
}
