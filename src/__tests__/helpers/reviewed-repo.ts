import { setImmediate } from "node:timers/promises";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import type {
	Review,
	SessionCommit,
	Thread,
} from "../../lib/command-replies.js";
import type { ReviewComments } from "../../lib/review/review-comments.svelte.js";
import type { HeldReply } from "./next-replies.js";
import { openReviewComments } from "./open-review-comments.js";
import { RepositoryReadHost } from "./repository-read-host.js";
import { aReview } from "./review-fixture.js";
import { aReviewId, aThreadId } from "./review-ids.js";
import { aSessionCommit } from "./session-commit-fixture.js";
import { type StoredReview, StoredReviews } from "./stored-reviews.js";
import { aThread } from "./thread-fixture.js";

const PATH = "/repo";

export const review: Review = aReview({
	id: aReviewId("REVIEW01"),
	thread_count: 1,
	unresolved_count: 1,
});
export const thread: Thread = aThread({
	id: aThreadId("c1"),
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
	id: aReviewId("REVIEW02"),
	title: "Second pass",
};
export const otherThread = aThread({
	id: aThreadId("c2"),
	review_id: other.id,
});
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

export function ofReview(id: string) {
	return ({ reviewId }: { readonly reviewId: string }) => reviewId === id;
}

export interface PickDuringRefresh {
	readonly every: HeldReply<"read_reviews">;
	readonly one: HeldReply<"read_review">;
	readonly refreshed: Promise<void>;
	readonly picked: Promise<void>;
}

interface CreationDuringRefresh {
	readonly older: HeldReply<"read_reviews">;
	readonly newer: HeldReply<"read_reviews">;
	readonly refreshed: Promise<void>;
	readonly picked: Promise<void>;
}

export class ReviewedRepo {
	readonly host = RepositoryReadHost.untilTestEnds();
	readonly #scheduler = new FakeScheduler();
	readonly #store = new StoredReviews(this.host);
	#held: readonly StoredReview[] = [];

	constructor() {
		this.#store.snapshots = {
			working_tree_snapshot: "wt1",
			index_snapshot: null,
		};
		this.host.seedResponse("refresh_thread_staleness", 0);
		this.host.seedResponse("refresh_thread_ref_staleness", 0);
		this.holds(stored);
	}

	holds(...reviews: readonly StoredReview[]): void {
		this.#held = reviews;
		this.#store.hold(PATH, reviews, reviews.at(0)?.review.id ?? null);
	}

	movesActiveTo(id: string): void {
		this.#store.hold(PATH, this.#held, aReviewId(id));
	}

	async open(path = PATH): Promise<ReviewComments> {
		const comments = openReviewComments(path, this.#scheduler);
		await this.settle();

		return comments;
	}

	async openShowing(id: string): Promise<ReviewComments> {
		const comments = await this.open();
		await comments.select(aReviewId(id));

		return comments;
	}

	async pickDuringRefresh(
		comments: ReviewComments,
		id: string,
	): Promise<PickDuringRefresh> {
		this.movesActiveTo(id);
		const every = this.host.holdNextReply("read_reviews");
		const one = this.host.holdNextReply("read_review", ofReview(id));
		const refreshed = comments.refresh();
		await this.settle();

		return { every, one, refreshed, picked: comments.select(aReviewId(id)) };
	}

	async createDuringRefresh(
		comments: ReviewComments,
		created: StoredReview,
	): Promise<CreationDuringRefresh> {
		const older = this.host.holdNextReply("read_reviews");
		const newer = this.host.holdNextReply("read_reviews");
		const refreshed = comments.refresh();
		await this.settle();
		this.holds(created, ...this.#held);

		return {
			older,
			newer,
			refreshed,
			picked: comments.select(created.review.id),
		};
	}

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
