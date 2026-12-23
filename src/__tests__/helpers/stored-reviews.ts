import type {
	Review,
	SessionCommit,
	Thread,
} from "../../lib/command-replies.js";
import type { TrunkError } from "../../lib/invoke.js";
import { aMarkup } from "./markup.js";
import type { RepositoryReadHost } from "./repository-read-host.js";
import { aReview } from "./review-fixture.js";
import { aSessionCommit } from "./session-commit-fixture.js";
import { aThread } from "./thread-fixture.js";

export interface StoredReview {
	readonly review: Review;
	readonly threads: readonly Thread[];
	readonly commits: readonly SessionCommit[];
}

interface RepositoryReviews {
	readonly reviews: readonly StoredReview[];
	activeReviewId: string | null;
}

/** "open review", which holds one open thread unless a test says otherwise. */
export function openReview(
	threads: readonly Thread[] = [threadOf("open")],
): StoredReview {
	return storedReview("open", threads);
}

/** "done review", which holds one done thread unless a test says otherwise. */
export function doneReview(
	threads: readonly Thread[] = [threadOf("done")],
): StoredReview {
	return storedReview("done", threads);
}

/** Each repository's reviews, answered to the window as the backend's store does. */
export class StoredReviews {
	private readonly byPath = new Map<string, RepositoryReviews>();
	private refusal: TrunkError | null = null;

	constructor(private readonly host: RepositoryReadHost) {
		host.answers("list_reviews", ({ path }) => this.list(path));
		host.answers(
			"get_active_review",
			({ path }) => this.byPath.get(String(path))?.activeReviewId ?? null,
		);
		host.answers("list_threads", (args) => this.asked(args)?.threads ?? []);
		host.answers(
			"list_session_commits",
			(args) => this.asked(args)?.commits ?? [],
		);
		host.answers("set_active_review", ({ path, reviewId }) =>
			this.activate(String(path), String(reviewId)),
		);
	}

	/** Puts `reviews` in the repository at `path`, the first of them active. */
	seed(path: string, ...reviews: readonly StoredReview[]): void {
		this.hold(path, reviews, reviews[0].review.id);
	}

	/** Puts `reviews` in the repository at `path` in place of what it held. */
	hold(
		path: string,
		reviews: readonly StoredReview[],
		activeReviewId: string | null,
	): void {
		this.byPath.set(path, { reviews: reviews.map(owned), activeReviewId });
	}

	/** Has every listing fail with `error` until the store is told to answer. */
	refuseToList(error: TrunkError): void {
		this.refusal = error;
	}

	listAgain(): void {
		this.refusal = null;
	}

	private list(path: unknown): readonly Review[] {
		if (this.refusal !== null) throw this.refusal;

		return this.reviewsIn(path).map(({ review }) => review);
	}

	private reviewsIn(path: unknown): readonly StoredReview[] {
		return this.byPath.get(String(path))?.reviews ?? [];
	}

	/** The review a read names, or the repository's active one. */
	private asked({
		path,
		reviewId,
	}: Record<string, unknown>): StoredReview | undefined {
		const id = reviewId ?? this.byPath.get(String(path))?.activeReviewId;

		return this.reviewsIn(path).find(({ review }) => review.id === id);
	}

	private async activate(path: string, reviewId: string): Promise<null> {
		const stored = this.byPath.get(path);
		if (!stored) throw new Error(`${path} holds no review`);

		stored.activeReviewId = reviewId;
		await this.host.emit("reviews-changed", path);

		return null;
	}
}

/** `stored` with each thread naming the review it is in. */
function owned(stored: StoredReview): StoredReview {
	const review_id = stored.review.id;

	return {
		...stored,
		threads: stored.threads.map((thread) => ({ ...thread, review_id })),
	};
}

function storedReview(
	state: "open" | "done",
	threads: readonly Thread[],
): StoredReview {
	const id = `review-${state}`;

	return {
		review: aReview({
			id,
			title: `${state} review`,
			thread_count: threads.length,
			unresolved_count: threads.filter((thread) => thread.state === "open")
				.length,
		}),
		threads,
		commits: [
			aSessionCommit({
				oid: "commit-1",
				short_oid: "commit-1",
				summary: "First commit",
			}),
		],
	};
}

function threadOf(state: "open" | "done"): Thread {
	return aThread({
		id: `thread-${state}`,
		text: `${state} thread`,
		text_html: aMarkup(`${state} thread`),
		commit_oid: "commit-1",
		state,
		allowed_transitions: state === "open" ? ["done", "dismissed"] : ["open"],
	});
}
