import type { CommitReview } from "../../lib/review/commit-review.js";
import { ReviewEditorStore } from "../../lib/review/review-editors.svelte.js";
import { ALL_THREADS } from "../../lib/review/review-filter.js";

/** Builds what a commit's pane reads of the review, with no thread in it. A copy
 *  with other parts keeps what is being written in this one. */
export class CommitReviewBuilder {
	readonly #overrides: Partial<CommitReview>;

	constructor(overrides: Partial<CommitReview> = {}) {
		this.#overrides = overrides;
	}

	build(): CommitReview {
		const editors = new ReviewEditorStore();
		const { comments = { threads: [], activeReview: null } } = this.#overrides;

		return {
			comments,
			filter: ALL_THREADS,
			tallies: { byFile: new Map() },
			commitNoteEditor: (thread) =>
				editors.thread(thread.review_id, "commit-notes", thread.id),
			commitNoteDraft: (commitOid) =>
				editors.draft(comments.activeReview?.id ?? null, {
					surface: "commit-note",
					target: commitOid,
				}),
			...this.#overrides,
		};
	}
}
