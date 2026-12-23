import type { ComponentProps } from "svelte";
import type ReviewPanel from "../../components/review/ReviewPanel.svelte";
import { ReviewEditorStore } from "../../lib/review/review-editors.svelte.js";
import { ALL_THREADS } from "../../lib/review/review-filter.js";
import { createReviewSession } from "../../lib/review/review-session.svelte.js";

/** A diff leaf that takes a new comment and shows every thread. */
export const commentingLeaf = {
	takesComments: true,
	reviewFilter: ALL_THREADS,
};

/** A diff panel that takes a comment now and shows every thread. */
export const commentingDiff = commentingLeaf;

/** A count surface with no thread counted on any commit or file. */
export function noReviewCounts() {
	return {
		commentTallies: new Map(),
	};
}

/** A commit surface that shows every thread and counts none. */
export function uncountedReview() {
	return { ...noReviewCounts(), reviewFilter: ALL_THREADS };
}

type ReviewPanelProps = ComponentProps<typeof ReviewPanel>;

/** What every review panel mount passes, over the session owner the test
 *  drives. A test names only the props its behavior turns on. */
export function reviewPanelProps(
	props: Partial<ReviewPanelProps> & Pick<ReviewPanelProps, "reviewComments">,
): ReviewPanelProps {
	const editors = new ReviewEditorStore();

	return {
		repoPath: "/repo",
		session: createReviewSession(),
		onJump: () => {},
		onJumpToCommit: () => {},
		oncommentonfile: () => {},
		onopenfile: () => {},
		threadFilter: ALL_THREADS,
		onthreadfilterchange: () => {},
		editorNoteSessionFor: (reviewId, surface) =>
			editors.note(reviewId, surface),
		windowFocused: false,
		keysActive: true,
		shown: true,
		headBranch: null,
		editorSessionForThread: (thread) =>
			editors.thread(thread.review_id, "review-panel", thread.id),
		tabActive: true,
		reviewList: null,
		...props,
	};
}
