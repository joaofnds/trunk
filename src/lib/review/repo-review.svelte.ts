import { onDestroy, tick, untrack } from "svelte";
import { onAppEvent } from "../app-event.js";
import type { ReviewId, Thread } from "../command-replies.js";
import type { Scheduler } from "../scheduler.js";
import { isUpdateFrozen } from "../update-freeze.js";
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

interface RepoReviewView {
	readonly tabActive: () => boolean;
	readonly windowReviews: () => boolean;
	readonly filter: () => ReviewFilter;
	readonly review: (open: boolean) => void;
	readonly ontoggle: (open: boolean) => void;
}

export class RepoReview {
	readonly session = new ReviewSession();
	#entered = $state(false);
	#windowReviewed: boolean;
	#asked: boolean | null = null;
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
		this.#windowReviewed = view.windowReviews();
		this.comments = new ReviewComments(repo, scheduler);
		provideSigningReviewer(repo);
		onDestroy(() => this.comments.destroy());
		$effect(() => this.comments.setActive(view.tabActive()));
		$effect(() => this.#followWindow());
		$effect(() => this.#dropDeadEditors());
		onAppEvent("review-show-panel", () => {
			if (!isUpdateFrozen() && view.tabActive() && this.open) {
				this.session.showPanel();
			}
		});
	}

	get open(): boolean {
		return this.session.active;
	}

	/** The panel stays mounted once shown, so the reader comes back to it as
	 *  they left it. */
	get entered(): boolean {
		return this.#entered;
	}

	/** The pick of a shown review outlives review mode, so outside it a diff
	 *  shows the active review's. */
	get diffThreads(): readonly Thread[] {
		return this.open ? this.comments.diffThreads : this.comments.threads;
	}

	async show(open: boolean): Promise<void> {
		if (this.open === open) return;

		this.#asked = open;
		this.view.review(open);
		await tick();
	}

	composerFor(target: ReviewComposerTarget | null) {
		return this.editors.composer(target, this.comments.activeReviewId);
	}

	notesOn(oid: string): readonly Thread[] {
		return this.comments.threads.filter(
			({ anchor, commit_oid }) => anchor === null && commit_oid === oid,
		);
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

	/** A tab switch keeps its review under the other tab, and ending review
	 *  ends it in every tab. */
	#followWindow() {
		const reviews = this.view.windowReviews();
		const toggled = reviews !== this.#windowReviewed;
		const asked = this.#asked === reviews;
		this.#windowReviewed = reviews;
		this.#asked = null;
		if (reviews && !this.view.tabActive()) return;

		untrack(() => {
			if (toggled && !asked) this.view.ontoggle(reviews);
			if (this.open === reviews) return;

			if (reviews) this.session.enter();
			else this.session.leave();
			this.#entered ||= reviews;
		});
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
