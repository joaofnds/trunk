import { tick } from "svelte";
import type { ReviewId } from "../command-replies.js";
import { errorMessage, reportErrorToast } from "../error-report.js";
import { getDraft } from "./review-comment-actions.js";
import type { ReviewComments } from "./review-comments.svelte.js";
import {
	isDraftOn,
	type ReviewComposerTarget,
} from "./review-composer.svelte.js";
import type { ReviewEditorStore } from "./review-editors.svelte.js";
import {
	clearReviewUpdateSnapshot,
	getReviewUpdateSnapshot,
	restoreReviewUpdateComposer,
} from "./review-update-snapshot.js";

interface ReviewDraftRecoveryView {
	/** The repository on show, or null once its view is gone. */
	readonly repository: () => string | null;
	readonly comments: ReviewComments;
	readonly editors: ReviewEditorStore;
	/** Shows the file the draft was being written on. */
	readonly open: (target: ReviewComposerTarget) => Promise<void>;
	/** Whether the view shows the draft written on `target`. */
	readonly shows: (
		target: ReviewComposerTarget,
		reviewId: ReviewId | null,
	) => boolean;
}

/**
 * Reopens the comment an update interrupted, on the file it was being written
 * on. A draft that cannot be put back exactly stays saved, and `error` says why.
 */
export class ReviewDraftRecovery {
	#loaded = $state(false);
	#error = $state<string | null>(null);
	/** Settles once the comment is open again, or reported lost. */
	readonly finished: Promise<void>;

	constructor(view: ReviewDraftRecoveryView) {
		this.finished = this.#recover(view);
	}

	get loaded(): boolean {
		return this.#loaded;
	}

	get error(): string | null {
		return this.#error;
	}

	async #recover(view: ReviewDraftRecoveryView): Promise<void> {
		try {
			await recover(view);
		} catch (failure) {
			const message = "Could not restore the saved comment draft";
			this.#error = errorMessage(failure, message);
			reportErrorToast(failure, message);
		} finally {
			this.#loaded = true;
		}
	}
}

async function recover(view: ReviewDraftRecoveryView): Promise<void> {
	const repository = view.repository();
	if (repository === null) return;

	const saved = await getReviewUpdateSnapshot(repository);
	if (saved === null || view.repository() === null) return;

	const draft = await getDraft(repository);
	if (
		draft === null ||
		draft.text !== saved.text ||
		!isDraftOn(draft, saved.captured)
	)
		throw new Error(
			"The saved update draft differs from the current draft. Both have been retained for recovery.",
		);
	await view.comments.refresh();
	const reviewId = view.comments.activeReviewId;
	if (reviewId !== saved.reviewId)
		throw new Error(
			"Switch back to the draft's original review and reopen this tab to recover it. The draft has been retained.",
		);

	await view.open(saved.target);
	if (view.repository() === null) return;

	await restoreReviewUpdateComposer(view.editors, saved, reviewId);
	await tick();
	if (!view.shows(saved.target, reviewId))
		throw new Error(
			"The saved comment view could not open. The draft has been retained for recovery.",
		);

	await clearReviewUpdateSnapshot(repository);
}
