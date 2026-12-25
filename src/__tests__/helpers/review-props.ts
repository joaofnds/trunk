import type { ComponentProps } from "svelte";
import type ReviewPanel from "../../components/review/ReviewPanel.svelte";
import type { ReviewId, Thread } from "../../lib/command-replies.js";
import { ReviewEditorStore } from "../../lib/review/review-editors.svelte.js";
import { ALL_THREADS } from "../../lib/review/review-filter.js";

export const commentingDiff = {
	takesComments: true,
	reviewFilter: ALL_THREADS,
};

export function noReviewCounts() {
	return {
		commentTallies: new Map(),
	};
}

export function commitOutsideReview() {
	return {
		...noReviewCounts(),
		...freshCommitEditors(),
		reviewFilter: ALL_THREADS,
		reviewComments: { threads: [], activeReview: null },
		activeReviewId: null,
	};
}

export function freshCommitEditors() {
	const editors = new ReviewEditorStore();

	return {
		editorSessionForThread: (thread: Thread) =>
			editors.thread(thread.review_id, "commit-notes", thread.id),
		editorDraftFor: (
			reviewId: ReviewId | null,
			labels: { readonly surface: string; readonly target: string },
		) => editors.draft(reviewId, labels),
	};
}

type ReviewPanelProps = ComponentProps<typeof ReviewPanel>;

export function reviewPanelProps(
	props: Partial<ReviewPanelProps> & Pick<ReviewPanelProps, "reviewComments">,
): ReviewPanelProps {
	const editors = new ReviewEditorStore();

	return {
		repoPath: "/repo",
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
