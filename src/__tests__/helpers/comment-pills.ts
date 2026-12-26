import { render } from "@testing-library/svelte";
import CommentBadge from "../../components/CommentBadge.svelte";
import type { ReviewTally } from "../../lib/review/review-filter.js";

export const COMMENT_BADGE = '[data-testid="comment-badge"]';
export const COMMENT_PILL = '[data-testid="comment-badge-pill"]';

const TONE = /--color-thread-([a-z]+)/;

/** The comment counts drawn under `within`, each with the thread state whose
 *  color it takes, as `2 open`. */
export function commentPills(within: ParentNode): string[] {
	return Array.from(
		within.querySelectorAll<HTMLElement>(COMMENT_PILL),
		(pill) => {
			const tone = pill.style.getPropertyValue("--thread-tone");
			return `${pill.textContent?.trim()} ${TONE.exec(tone)?.[1]}`;
		},
	);
}

export function pillsOf(tally: ReviewTally): string[] {
	const { container } = render(CommentBadge, { props: { tally } });
	return commentPills(container);
}
