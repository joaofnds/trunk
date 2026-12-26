import type { Review } from "../command-replies.js";

export function holdsBatch(
	review: Pick<Review, "pending_count"> | null,
): boolean {
	return review !== null && review.pending_count > 0;
}
