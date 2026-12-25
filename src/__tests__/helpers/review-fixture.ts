import type { Review } from "../../lib/command-replies.js";
import { aReviewId } from "./review-ids.js";

export const FIXTURE_REVIEW_ID = aReviewId("REVIEW01");

export function aReview(overrides: Partial<Review> = {}): Review {
	return {
		id: FIXTURE_REVIEW_ID,
		title: "Review 2026-08-12",
		state: "settled",
		visible_to_agent: false,
		archived: false,
		thread_count: 0,
		unresolved_count: 0,
		pending_count: 0,
		created_at: 0,
		...overrides,
	};
}
