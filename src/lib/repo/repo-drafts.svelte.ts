import type { MergePicksStore } from "../merge/merge-picks.js";
import type { RepoReview } from "../review/repo-review.svelte.js";
import type { ReviewComposerTarget } from "../review/review-composer.svelte.js";
import { ReviewDraftRecovery } from "../review/review-draft-recovery.svelte.js";
import { CommitFormSession } from "../staging/commit-form-session.svelte.js";
import { SavedCommitDraft } from "../staging/saved-commit-draft.svelte.js";
import { keepDraftsThroughUpdate } from "../updates/drafts-for-update.js";

interface RepoDraftsView {
	readonly repoPath: string;
	/** The repository on show, or null once its view is gone. */
	readonly repository: () => string | null;
	readonly review: RepoReview;
	readonly mergePicks: () => MergePicksStore;
	/** Shows the file a comment was being written on. */
	readonly open: (target: ReviewComposerTarget) => Promise<void>;
	/** Where a comment on the diff on show would go, or null while none shows. */
	readonly composerTarget: () => ReviewComposerTarget | null;
	/** Told once what an update interrupted is back, or why it is not. */
	readonly onrecovered: (error: string | null) => void;
}

/**
 * What the user is writing in a repository's tab, put back after an update
 * interrupted it and kept for the next one. Construct during component
 * initialisation.
 */
export class RepoDrafts {
	readonly form = new CommitFormSession();
	readonly commit: SavedCommitDraft;

	constructor(view: RepoDraftsView) {
		const { comments, editors } = view.review;
		this.commit = new SavedCommitDraft({
			repository: () => view.repoPath,
			form: this.form,
		});
		const comment = new ReviewDraftRecovery({
			repository: view.repository,
			comments,
			editors,
			open: view.open,
			shows: (target, reviewId) => {
				const shown = view.composerTarget();
				return (
					shown !== null &&
					view.review.composerFor(shown) === editors.composer(target, reviewId)
				);
			},
		});
		void Promise.all([this.commit.restored, comment.finished]).then(() => {
			if (view.repository() !== null) {
				view.onrecovered(this.commit.error ?? comment.error);
			}
		});
		keepDraftsThroughUpdate({
			repository: () => view.repoPath,
			form: this.form,
			editors,
			mergePicks: view.mergePicks,
			savedCommit: this.commit,
			savedComment: comment,
		});
	}
}
