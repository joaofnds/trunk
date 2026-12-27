import type { Delivery } from "../command-arguments.js";
import type { Review } from "../command-replies.js";

/** Join the batch the comment's review holds, offer to start one, or leave an
 *  edited comment where it is. */
export type BatchChoice = "join" | "offer" | "none";

export function holdsBatch(
	review: Pick<Review, "pending_count"> | null,
): boolean {
	return review !== null && review.pending_count > 0;
}

export function newCommentBatch(batchHeld: boolean): BatchChoice {
	return batchHeld ? "join" : "offer";
}

export function submittedAs(batch: BatchChoice): Delivery {
	return batch === "join" ? "hold" : "send";
}
