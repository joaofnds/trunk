import type { ReviewComments } from "../../../lib/review/review-comments.svelte.js";

export function shownContents(comments: ReviewComments) {
	return {
		reviewId: comments.shownReviewId,
		readState: comments.shownReadState,
		threads: comments.shownThreads.map(({ id }) => id),
		diffThreads: comments.diffThreads.map(({ id }) => id),
	};
}
