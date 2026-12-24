import type {
	RepositoryReviews,
	ReviewContents,
	ReviewId,
	ReviewSnapshots,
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

/** What a read of the review store found, or why it found nothing. */
export type StoreRead<Found> =
	| { readonly found: Found }
	| { readonly failure: ReadFailure };

export const NO_SNAPSHOTS: ReviewSnapshots = {
	working_tree_snapshot: null,
	index_snapshot: null,
};

export function readReviews(
	path: string,
): Promise<StoreRead<RepositoryReviews>> {
	return outcomeOf(safeInvoke("read_reviews", { path }));
}

export function readReview(
	path: string,
	reviewId: ReviewId,
): Promise<StoreRead<ReviewContents>> {
	return outcomeOf(safeInvoke("read_review", { path, reviewId }));
}

async function outcomeOf<Found>(
	read: Promise<Found>,
): Promise<StoreRead<Found>> {
	try {
		return { found: await read };
	} catch (error) {
		return {
			failure: {
				message: errorMessage(error, "Failed to read the review store"),
				worthShowing: !failedForNoConnection(error),
			},
		};
	}
}
