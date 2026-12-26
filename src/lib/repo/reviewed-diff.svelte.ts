import type { ReviewSnapshots, Thread } from "../command-replies.js";
import type { DiffReview } from "../diff/diff-review.js";
import type { ReviewComposerTarget } from "../review/composer-target.js";
import type { RepoReview } from "../review/repo-review.svelte.js";
import type { ReviewComposerSession } from "../review/review-composer.svelte.js";
import type { ReviewFilter } from "../review/review-filter.js";

export interface CommentedDiff {
	readonly composerTarget: ReviewComposerTarget | null;
	commentsIn(
		threads: readonly Thread[],
		snapshots: ReviewSnapshots,
	): readonly Thread[];
}

interface ReviewedDiffView {
	readonly review: RepoReview;
	readonly diff: CommentedDiff;
	readonly filter: () => ReviewFilter;
	/** In review mode a diff shows the review that was picked, and takes a comment
	 *  even while threads are hidden. The pick outlives the mode, so outside it a
	 *  diff shows the active review. */
	readonly inReviewMode: () => boolean;
}

/** Getters, so the diff reads each of these alone. Gathered into one derived
 *  object, they would all count as changed when a comment arrives, and the diff
 *  would drop the lines selected in it. */
export class ReviewedDiff implements DiffReview {
	readonly threads = $derived.by(() => {
		const comments = this.view.review.comments;

		return this.view.diff.commentsIn(
			this.view.inReviewMode() ? comments.diffThreads : comments.threads,
			comments.snapshots,
		);
	});

	constructor(private readonly view: ReviewedDiffView) {}

	get active() {
		return this.view.review.comments.activeReview;
	}

	get filter(): ReviewFilter {
		return this.view.filter();
	}

	get takesComments(): boolean {
		if (this.composerTarget === null) return false;

		return this.view.inReviewMode() || this.filter !== "none";
	}

	get composer(): ReviewComposerSession {
		return this.view.review.composerFor(this.composerTarget);
	}

	get composerTarget(): ReviewComposerTarget | null {
		return this.view.diff.composerTarget;
	}

	get editorFor() {
		return this.view.review.diffEditor;
	}
}
