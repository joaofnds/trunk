import type { ReviewComments } from "../../lib/review/review-comments.svelte.js";

/** What the panel and the diff draw of the review on screen, each thread by its
 *  id. */
export function shownContents(comments: ReviewComments) {
	return {
		reviewId: comments.shownReviewId,
		readState: comments.shownReadState,
		threads: comments.shownThreads.map(({ id }) => id),
		diffThreads: comments.diffThreads.map(({ id }) => id),
	};
}
