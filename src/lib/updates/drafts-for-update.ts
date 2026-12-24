import {
	type MergePicksStore,
	mergeDraftBlocker,
} from "../merge/merge-picks.js";
import type { ReviewDraftRecovery } from "../review/review-draft-recovery.svelte.js";
import type { ReviewEditorStore } from "../review/review-editors.svelte.js";
import {
	clearReviewUpdateSnapshot,
	flushReviewComposerForUpdate,
} from "../review/review-update-snapshot.js";
import { flushCommitDraftForUpdate } from "../staging/commit-drafts.js";
import type { CommitFormSession } from "../staging/commit-form-session.svelte.js";
import type { SavedCommitDraft } from "../staging/saved-commit-draft.svelte.js";
import { registerUpdateParticipant } from "./updates-context.js";

interface UnfinishedWork {
	readonly repository: () => string;
	readonly form: CommitFormSession;
	readonly editors: ReviewEditorStore;
	readonly mergePicks: () => MergePicksStore;
	readonly savedCommit: SavedCommitDraft;
	readonly savedComment: ReviewDraftRecovery;
}

/**
 * Saves the commit message and the comment being written before an update
 * restarts the app, and holds the update while any of them could be lost.
 *
 * Call during component initialisation.
 */
export function keepDraftsThroughUpdate(work: UnfinishedWork) {
	registerUpdateParticipant({
		capture: () => {
			const { form, savedCommit, savedComment } = work;
			const path = work.repository();
			const draft = { ...form.draft };
			const review = work.editors.captureUpdate();

			return {
				generation: JSON.stringify([
					path,
					draft,
					review.generation,
					savedCommit.loaded,
					savedComment.loaded,
				]),
				blocker: updateBlocker(work, review.blocker),
				flush: async (permit) => {
					savedCommit.forgetUnsaved();
					await flushCommitDraftForUpdate(path, draft, permit);
					await flushReviewComposerForUpdate(path, review.composer, permit);
				},
				discard: () => clearReviewUpdateSnapshot(path),
			};
		},
	});
}

function updateBlocker(
	{ repository, mergePicks, savedCommit, savedComment }: UnfinishedWork,
	review: string | null,
): string | null {
	if (savedCommit.error !== null) return savedCommit.error;
	if (!savedCommit.loaded || !savedComment.loaded)
		return "Wait for saved drafts to finish loading before restarting.";

	return (
		savedComment.error ??
		review ??
		mergeDraftBlocker(mergePicks(), repository(), "restarting")
	);
}
