import { onDestroy, tick, untrack } from "svelte";
import { onAppEvent } from "./app-event.js";
import type { Thread } from "./command-replies.js";
import { buildCommentTallies } from "./comment-tallies.js";
import {
	ReviewComments,
	type ReviewCommentsManager,
} from "./review-comments.svelte.js";
import type { ReviewComposerTarget } from "./review-composer.svelte.js";
import {
	type ReviewEditorHost,
	ReviewEditorStore,
} from "./review-editors.svelte.js";
import { createReviewSession } from "./review-session.svelte.js";
import { provideSigningReviewer } from "./reviewer.svelte.js";
import type { Scheduler } from "./scheduler.js";
import type { ReviewFilter } from "./types.js";
import { isUpdateFrozen } from "./updates-lifecycle.js";

interface RepoReviewView {
	/** Whether the repository's tab is the one on screen. */
	readonly tabActive: () => boolean;
	/** Whether the window is in review mode. */
	readonly windowReviews: () => boolean;
	/** What the graph and the diff show of the review. */
	readonly filter: () => ReviewFilter;
	/** Puts the window in review mode, or out of it. */
	readonly review: (open: boolean) => void;
	/** Told that the reader is about to open the review here, or closed it, from
	 *  the toolbar or the menu. */
	readonly ontoggle: (open: boolean) => void;
}

/** The review of one repository: its comments, what the user is writing in it,
 *  and whether its tab shows it. Construct during component initialisation. */
export class RepoReview {
	readonly session = createReviewSession();
	#entered = $state(false);
	/** Whether the window was last seen in review mode. */
	#windowReviewed: boolean;
	/** The mode this tab asked the window for. */
	#asked: boolean | null = null;
	/** Every view of the tab reads its comments here, so one change reaches them
	 *  all. */
	readonly comments: ReviewCommentsManager;
	readonly editors = new ReviewEditorStore();
	readonly panelEditor = this.#editorsIn("review-panel");
	readonly commitNoteEditor = this.#editorsIn("commit-notes");
	readonly diffEditor = this.#editorsIn("diff");
	/** Every badge counts the filtered threads. The review panel holds them all,
	 *  so a filter never hides one from what ends, copies or lists the review. */
	readonly tallies = $derived.by(() =>
		buildCommentTallies(
			this.comments.threads,
			this.comments.snapshots,
			this.view.filter(),
		),
	);

	constructor(
		repo: string,
		scheduler: Scheduler,
		private readonly view: RepoReviewView,
	) {
		this.#windowReviewed = view.windowReviews();
		this.comments = new ReviewComments(repo, scheduler);
		provideSigningReviewer(repo);
		onDestroy(() => this.comments.destroy());
		$effect(() => this.comments.setActive(view.tabActive()));
		$effect(() => this.#followWindow());
		$effect(() => this.#dropDeadEditors());
		// The toolbar's Review button, pressed while a diff covers the review.
		onAppEvent("review-show-panel", () => {
			if (!isUpdateFrozen() && view.tabActive() && this.open)
				this.session.showPanel();
		});
	}

	/** Whether the tab is in review mode. */
	get open(): boolean {
		return this.session.state.reviewActive;
	}

	/** Whether the tab was ever in review mode. Its panel stays mounted from then
	 *  on, so the reader comes back to it as they left it. */
	get entered(): boolean {
		return this.#entered;
	}

	/** The threads a diff shows. The pick of a shown review outlives review mode,
	 *  so outside it a diff shows the active review's. */
	get diffThreads(): Thread[] {
		return this.open ? this.comments.diffThreads : this.comments.threads;
	}

	/** Puts the window in review mode or out of it, as a step of the reader's
	 *  that leads there. */
	async show(open: boolean): Promise<void> {
		if (this.open === open) return;

		this.#asked = open;
		this.view.review(open);
		await tick();
	}

	composerFor(target: ReviewComposerTarget) {
		return this.editors.composer(target, this.comments.activeReviewId);
	}

	/** The comments on the whole of a commit, which its details show. */
	notesOn(oid: string): Thread[] {
		return this.comments.threads.filter(
			({ anchor, commit_oid }) => anchor === null && commit_oid === oid,
		);
	}

	readonly noteEditor = (reviewId: string | null, surface: string) =>
		this.editors.note(reviewId, surface);

	readonly draftEditor = (
		reviewId: string | null,
		surface: string,
		target: string,
	) => this.editors.draft(reviewId, surface, target);

	#editorsIn(host: ReviewEditorHost) {
		return (thread: Thread) =>
			this.editors.thread(thread.review_id, host, thread.id);
	}

	/** Joins review mode when the tab comes on screen. A tab switch keeps its
	 *  review under the other tab, and ending review ends it in every tab. */
	#followWindow() {
		const reviews = this.view.windowReviews();
		const toggled = reviews !== this.#windowReviewed;
		const asked = this.#asked === reviews;
		this.#windowReviewed = reviews;
		this.#asked = null;
		if (reviews && !this.view.tabActive()) return;

		untrack(() => {
			if (toggled && !asked) this.view.ontoggle(reviews);
			if (this.open !== reviews) this.session.setReviewActive(reviews);
			this.#entered ||= reviews;
		});
	}

	/** Forgets what was being written on a thread or a reply that is gone. It
	 *  reads the whole active review, since a thread a filter hides is not gone. */
	#dropDeadEditors() {
		void this.comments.revision;
		this.editors.reconcile({
			reviewId: this.comments.activeReviewId,
			threads: this.comments.threads,
			authoritative: this.comments.threadsAuthoritative,
		});
	}
}
