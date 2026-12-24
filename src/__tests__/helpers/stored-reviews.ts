import type {
	RepositoryReviews,
	Review,
	ReviewContents,
	ReviewId,
	ReviewSnapshots,
	SessionCommit,
	Thread,
} from "../../lib/command-replies.js";
import type { TrunkError } from "../../lib/invoke.js";
import { NO_SNAPSHOTS } from "../../lib/review/review-store-read.js";
import { aMarkup } from "./markup.js";
import type { RepositoryReadHost } from "./repository-read-host.js";
import { aReview } from "./review-fixture.js";
import { aReviewId, aThreadId } from "./review-ids.js";
import { aSessionCommit } from "./session-commit-fixture.js";
import { aThread } from "./thread-fixture.js";

export interface StoredReview {
	readonly review: Review;
	readonly threads: readonly Thread[];
	readonly commits: readonly SessionCommit[];
}

interface HeldReviews {
	readonly reviews: readonly StoredReview[];
	readonly activeReviewId: ReviewId | null;
}

/** What the store answers while it holds `reviews`, the first of them active unless
 *  `activeReviewId` names another. */
export function reviewsRead(
	reviews: readonly StoredReview[],
	activeReviewId: ReviewId | null = reviews.at(0)?.review.id ?? null,
	snapshots: ReviewSnapshots = NO_SNAPSHOTS,
): RepositoryReviews {
	const active = reviews.find(({ review }) => review.id === activeReviewId);

	return {
		reviews: reviews.map(({ review }) => review),
		active: active ? contentsOf(active) : null,
		snapshots,
	};
}

export function contentsOf({
	review,
	threads,
	commits,
}: StoredReview): ReviewContents {
	return {
		review_id: review.id,
		threads: threads.map((thread) => ({ ...thread, review_id: review.id })),
		commits: Array.from(commits),
	};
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
	/** The snapshots of uncommitted work every repository has. */
	snapshots = NO_SNAPSHOTS;
	private readonly byPath = new Map<string, HeldReviews>();
	private refusal: TrunkError | null = null;

	constructor(private readonly host: RepositoryReadHost) {
		host.answers("read_reviews", ({ path }) => this.read(String(path)));
		host.answers("read_review", ({ path, reviewId }) =>
			this.readOne(String(path), aReviewId(String(reviewId))),
		);
		host.answers("set_active_review", ({ path, reviewId }) =>
			this.activate(String(path), aReviewId(String(reviewId))),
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
		activeReviewId: ReviewId | null,
	): void {
		this.byPath.set(path, { reviews, activeReviewId });
	}

	/** Has every read of all the reviews fail with `error` until the store is told to answer. */
	refuseToRead(error: TrunkError): void {
		this.refusal = error;
	}

	readAgain(): void {
		this.refusal = null;
	}

	private read(path: string): RepositoryReviews {
		if (this.refusal !== null) throw this.refusal;

		const held = this.byPath.get(path);

		return reviewsRead(
			held?.reviews ?? [],
			held?.activeReviewId ?? null,
			this.snapshots,
		);
	}

	private readOne(path: string, reviewId: ReviewId): ReviewContents {
		const stored = this.byPath
			.get(path)
			?.reviews.find(({ review }) => review.id === reviewId);
		if (!stored) throw new Error(`${path} holds no review ${reviewId}`);

		return contentsOf(stored);
	}

	private async activate(path: string, reviewId: ReviewId): Promise<null> {
		const stored = this.byPath.get(path);
		if (!stored) throw new Error(`${path} holds no review`);

		this.byPath.set(path, { ...stored, activeReviewId: reviewId });
		await this.host.emit("reviews-changed", path);

		return null;
	}
}

function storedReview(
	state: "open" | "done",
	threads: readonly Thread[],
): StoredReview {
	const id = aReviewId(`review-${state}`);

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
		id: aThreadId(`thread-${state}`),
		text: `${state} thread`,
		text_html: aMarkup(`${state} thread`),
		commit_oid: "commit-1",
		state,
		allowed_transitions: state === "open" ? ["done", "dismissed"] : ["open"],
	});
}
