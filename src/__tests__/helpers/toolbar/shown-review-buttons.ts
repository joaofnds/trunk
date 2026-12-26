import { render } from "@testing-library/svelte";
import ReviewButtons from "../../../components/toolbar/ReviewButtons.svelte";
import type { WindowReview } from "../../../lib/review/window-review.svelte.js";
import type { CommentCounts } from "../../../lib/tabs/tab-states.svelte.js";

export function showReviewButtons(
	review: WindowReview,
	counted: Partial<CommentCounts> = {},
) {
	render(ReviewButtons, {
		props: {
			review,
			comments: {
				view: 0,
				total: 0,
				viewTone: null,
				totalTone: null,
				...counted,
			},
		},
	});
}
