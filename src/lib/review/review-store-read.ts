import type {
	Review,
	ReviewSnapshots,
	SessionCommit,
	Thread,
} from "../command-replies.js";
import { errorMessage } from "../error-report.js";
import { safeInvoke } from "../invoke.js";
import { failedForNoConnection } from "../machines/machine-connections.svelte.js";

/** A read of the review store that failed. */
export interface ReadFailure {
	readonly message: string;
	/** False when no connection reached the repository's machine, which its tab
	 *  says by itself. */
	readonly worthShowing: boolean;
}

/** What the store holds for a repository, as far as its reads could tell. */
export interface ReviewStoreRead {
	/** Null when the listing failed, which cannot prove that a review is gone. */
	readonly reviews: Review[] | null;
	readonly activeReviewId: string | null;
	readonly snapshots: ReviewSnapshots;
	/** Empty unless the batch is certain to be the active review's. */
	readonly threads: Thread[];
	readonly threadsAuthoritative: boolean;
	readonly commits: SessionCommit[];
	/** Whether any read behind the active review failed. */
	readonly activeReviewFailed: boolean;
	readonly failure: ReadFailure | null;
}

export const NO_SNAPSHOTS: ReviewSnapshots = {
	working_tree_snapshot: null,
	index_snapshot: null,
};

/** One read that fails while the repository closes leaves the others' answers
 *  standing, so none of them keeps showing threads that are gone. */
export async function readReviewStore(path: string): Promise<ReviewStoreRead> {
	const [listed, active, snapshots, threads, commits] =
		await Promise.allSettled([
			safeInvoke("list_reviews", { path }),
			safeInvoke("get_active_review", { path }),
			safeInvoke("get_review_snapshots", { path }),
			safeInvoke("list_threads", { path }),
			safeInvoke("list_session_commits", { path }),
		]);
	const reviews = valueOr(listed, null);
	const activeReviewId = valueOr(active, null);
	const threadBatch = valueOr(threads, []);
	const threadsAuthoritative =
		active.status === "fulfilled" &&
		threads.status === "fulfilled" &&
		belongsToActiveReview(threadBatch, activeReviewId, reviews ?? []);

	return {
		reviews,
		activeReviewId,
		snapshots: valueOr(snapshots, NO_SNAPSHOTS),
		threads: threadsAuthoritative ? threadBatch : [],
		threadsAuthoritative,
		commits: valueOr(commits, []),
		activeReviewFailed: [listed, active, threads, commits].some(
			(result) => result.status === "rejected",
		),
		failure: firstFailure([listed, active, snapshots, threads, commits]),
	};
}

/** The threads and commits of one review, or why they could not be read. */
export type ReviewDetails =
	| { readonly threads: Thread[]; readonly commits: SessionCommit[] }
	| { readonly failure: ReadFailure };

export async function readReviewDetails(
	path: string,
	reviewId: string,
): Promise<ReviewDetails> {
	try {
		const [threads, commits] = await Promise.all([
			safeInvoke("list_threads", { path, reviewId }),
			safeInvoke("list_session_commits", { path, reviewId }),
		]);

		return { threads, commits };
	} catch (error) {
		return { failure: readFailure(error) };
	}
}

/** The threads and the active review come from separate reads, so a review
 *  switched between them answers with another review's threads. */
function belongsToActiveReview(
	threads: Thread[],
	activeReviewId: string | null,
	reviews: Review[],
): boolean {
	if (activeReviewId === null) return threads.length === 0;

	if (threads.length === 0)
		return reviews.some(
			({ id, thread_count }) => id === activeReviewId && thread_count === 0,
		);

	return threads.every((thread) => thread.review_id === activeReviewId);
}

function valueOr<Value, Fallback>(
	result: PromiseSettledResult<Value>,
	fallback: Fallback,
): Value | Fallback {
	return result.status === "fulfilled" ? result.value : fallback;
}

function firstFailure(
	results: PromiseSettledResult<unknown>[],
): ReadFailure | null {
	const failed = results.find((result) => result.status === "rejected");

	return failed === undefined ? null : readFailure(failed.reason);
}

function readFailure(error: unknown): ReadFailure {
	return {
		message: errorMessage(error, "Failed to read the review store"),
		worthShowing: !failedForNoConnection(error),
	};
}
