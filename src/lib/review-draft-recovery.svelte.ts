import { tick } from "svelte";
import type { Draft } from "./command-replies.js";
import { errorMessage, reportErrorToast } from "./error-report.js";
import { getDraft } from "./review-comment-actions.js";
import type { ReviewCommentsManager } from "./review-comments.svelte.js";
import type {
	ReviewComposerTarget,
	ReviewEditorStore,
	ReviewUpdateComposer,
} from "./review-editors.svelte.js";
import { clearReviewUpdateSnapshot, getReviewUpdateSnapshot } from "./store.js";
import { restoreReviewUpdateComposer } from "./updates-review.js";

interface ReviewDraftRecoveryView {
	/** The repository on show, or null once its view is gone. */
	readonly repository: () => string | null;
	readonly comments: ReviewCommentsManager;
	readonly editors: ReviewEditorStore;
	/** Shows the file the draft was being written on. */
	readonly open: (target: ReviewComposerTarget) => Promise<void>;
	/** Whether the view shows the draft written on `target`. */
	readonly shows: (
		target: ReviewComposerTarget,
		reviewId: string | null,
	) => boolean;
}

/**
 * Reopens the comment an update interrupted, on the file it was being written
 * on. A draft that cannot be put back exactly stays saved, and `error` says why.
 */
export function createReviewDraftRecovery(view: ReviewDraftRecoveryView) {
	let loaded = $state(false);
	let error = $state<string | null>(null);

	const finished = recover(view)
		.catch((failure: unknown) => {
			const message = "Could not restore the saved comment draft";
			error = errorMessage(failure, message);
			reportErrorToast(failure, message);
		})
		.finally(() => {
			loaded = true;
		});

	return {
		get loaded() {
			return loaded;
		},
		get error() {
			return error;
		},
		finished,
	};
}

async function recover(view: ReviewDraftRecoveryView): Promise<void> {
	const repository = view.repository();
	if (repository === null) return;

	const saved = await getReviewUpdateSnapshot(repository);
	if (saved === null || view.repository() === null) return;

	if (!isSavedDraft(await getDraft(repository), saved))
		throw new Error(
			"The saved update draft differs from the current draft. Both have been retained for recovery.",
		);
	await view.comments.refresh();
	if (view.comments.activeReviewId !== saved.reviewId)
		throw new Error(
			"Switch back to the draft's original review and reopen this tab to recover it. The draft has been retained.",
		);

	await view.open(saved.target);
	if (view.repository() === null) return;

	await restoreReviewUpdateComposer(view.editors, saved);
	await tick();
	if (!view.shows(saved.target, saved.reviewId))
		throw new Error(
			"The saved comment view could not open. The draft has been retained for recovery.",
		);

	await clearReviewUpdateSnapshot(repository);
}

function isSavedDraft(
	draft: Draft | null,
	{ text, captured }: ReviewUpdateComposer,
): boolean {
	if (draft === null || draft.anchor === null) return false;

	const { anchor } = draft;
	return (
		draft.text === text &&
		draft.whole_file === (captured.wholeFile === true) &&
		anchor.commit_oid === captured.anchor.commit_oid &&
		anchor.file_path === captured.anchor.file_path &&
		anchor.source === captured.anchor.source &&
		anchor.side === captured.anchor.side &&
		anchor.start_line === captured.anchor.start_line &&
		anchor.end_line === captured.anchor.end_line
	);
}
