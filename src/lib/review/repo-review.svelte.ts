import { onDestroy } from "svelte";
import type { ReviewId, Thread } from "../command-replies.js";
import type { Scheduler } from "../scheduler.js";
import { notesOnCommit } from "./comment-matching.js";
import { buildCommentTallies } from "./comment-tallies.js";
import { ReviewComments } from "./review-comments.svelte.js";
import type { ReviewComposerTarget } from "./review-composer.svelte.js";
import {
	type ReviewEditorHost,
	ReviewEditorStore,
} from "./review-editors.svelte.js";
import type { ReviewFilter } from "./review-filter.js";
import { ReviewSession } from "./review-session.svelte.js";
import { provideSigningReviewer } from "./reviewer.svelte.js";
import type { TabReview, WindowReview } from "./window-review.svelte.js";

interface RepoReviewView {
	readonly tabActive: () => boolean;
	readonly window: WindowReview;
	readonly filter: () => ReviewFilter;
	readonly showsPanel: () => boolean;
	readonly onopening: () => void;
	readonly onclosed: () => void;
}

export class RepoReview implements TabReview {
	readonly session = new ReviewSession(() => this.open);
	#entered = $state(false);
	readonly comments: ReviewComments;
	readonly editors = new ReviewEditorStore();
	readonly panelEditor = this.#editorsIn("review-panel");
	readonly commitNoteEditor = this.#editorsIn("commit-notes");
	readonly diffEditor = this.#editorsIn("diff");
	/** The review panel holds every thread, so a filter never hides one from
	 *  what ends, copies or lists the review. */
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
		this.comments = new ReviewComments(repo, scheduler);
		provideSigningReviewer(repo);
		onDestroy(() => this.comments.destroy());
		$effect(() => this.comments.setActive(view.tabActive()));
		onDestroy(view.window.join(this));
		$effect(() => {
			if (this.open && this.onScreen) this.#entered = true;
		});
		$effect(() => this.#dropDeadEditors());
	}

	get open(): boolean {
		return this.view.window.open;
	}

	get onScreen(): boolean {
		return this.view.tabActive();
	}

	get showsPanel(): boolean {
		return this.view.showsPanel();
	}

	get entered(): boolean {
		return this.#entered;
	}

	/** The pick of a shown review outlives review mode, so outside it a diff
	 *  shows the active review's. */
	get diffThreads(): readonly Thread[] {
		return this.open ? this.comments.diffThreads : this.comments.threads;
	}

	show(open: boolean): void {
		this.view.window.show(open, this);
	}

	showPanel(): void {
		this.session.showPanel();
	}

	opening(): void {
		this.view.onopening();
	}

	closed(): void {
		this.view.onclosed();
	}

	composerFor(target: ReviewComposerTarget | null) {
		return this.editors.composer(target, this.comments.activeReviewId);
	}

	notesOn(oid: string): readonly Thread[] {
		return notesOnCommit(this.comments.threads, oid);
	}

	readonly noteEditor = (reviewId: ReviewId | null, surface: string) =>
		this.editors.note(reviewId, surface);

	readonly draftEditor = (
		reviewId: ReviewId | null,
		{ surface, target }: { readonly surface: string; readonly target: string },
	) => this.editors.draft(reviewId, { surface, target });

	#editorsIn(host: ReviewEditorHost) {
		return (thread: Thread) =>
			this.editors.thread(thread.review_id, host, thread.id);
	}

	/** Reads the whole active review, since a thread a filter hides is not
	 *  gone. */
	#dropDeadEditors() {
		void this.comments.revision;
		this.editors.reconcile({
			reviewId: this.comments.activeReviewId,
			threads: this.comments.threads,
			authoritative: this.comments.threadsAuthoritative,
		});
	}
}
