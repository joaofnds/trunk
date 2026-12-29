import type {
	Reply,
	ReplyId,
	ReviewId,
	Thread,
	ThreadId,
} from "../command-replies.js";
import type { ReviewComposerTarget } from "./composer-target.js";
import { DraftText } from "./draft-text.svelte.js";
import { ReviewComposerSession } from "./review-composer.svelte.js";
import type { ReviewUpdateComposer } from "./saved-review-composer.js";

export class ThreadEditorSession {
	readonly rootEdit: DraftText;
	readonly reply: DraftText;
	readonly replyEdit: DraftText;
	readonly drafts: readonly DraftText[];
	repliesExpanded = $state(false);
	#editedReply = $state<ReplyId | null>(null);

	constructor(showSaved: () => Promise<void>) {
		this.rootEdit = new DraftText(showSaved);
		this.reply = new DraftText(showSaved);
		this.replyEdit = new DraftText(showSaved);
		this.drafts = [this.rootEdit, this.reply, this.replyEdit];
	}

	get editingReplyId(): ReplyId | null {
		return this.replyEdit.editing ? this.#editedReply : null;
	}

	editReply(id: ReplyId, text: string): void {
		if (this.replyEdit.busy !== null) return;

		this.#editedReply = id;
		this.replyEdit.open(text);
	}

	keepReplies(replies: readonly Reply[]): void {
		const edited = this.editingReplyId;
		if (edited !== null && !replies.some(({ id }) => id === edited)) {
			this.replyEdit.close();
		}
	}

	close(): void {
		for (const draft of this.drafts) draft.close();
		this.repliesExpanded = false;
	}
}

export type ReviewEditorHost = "review-panel" | "commit-notes" | "diff";

export class ReviewNoteEditorSession {
	#target = $state<string | null>(null);

	constructor(
		private readonly draftOn: (target: string) => DraftText,
		private readonly idle: DraftText,
		begunOn: string | null,
	) {
		this.#target = begunOn;
	}

	get target(): string | null {
		return this.draft.editing ? this.#target : null;
	}

	get draft(): DraftText {
		return this.#target === null ? this.idle : this.draftOn(this.#target);
	}

	open(target: string): void {
		const draft = this.draftOn(target);
		this.#target = target;
		if (!draft.editing) draft.open();
	}
}

interface ReviewThreadSnapshot {
	readonly reviewId: ReviewId | null;
	readonly threads: readonly Thread[];
	readonly authoritative: boolean;
}

interface ReviewUpdateCapture {
	readonly generation: string;
	readonly blocker: string | null;
	readonly composer: ReviewUpdateComposer | null;
}

interface ThreadSession {
	readonly reviewId: ReviewId | null;
	readonly threadId: ThreadId;
	readonly editors: ThreadEditorSession;
}

interface ComposerInReview {
	readonly reviewId: ReviewId | null;
	readonly session: ReviewComposerSession;
}

/** Each key names a review, so a draft written in one cannot be submitted
 *  into another after the active review changes. What was begun with no review
 *  goes on in the first there is. */
export class ReviewEditorStore {
	readonly #threads = new Map<string, ThreadSession>();
	readonly #drafts = new Map<string, DraftText>();
	readonly #notes = new Map<string, ReviewNoteEditorSession>();
	readonly #composers = new Map<string, ComposerInReview>();

	/** `showSaved` resolves once the app shows what was last saved. */
	constructor(private readonly showSaved: () => Promise<void>) {}

	thread(
		reviewId: ReviewId | null,
		host: ReviewEditorHost,
		threadId: ThreadId,
	): ThreadEditorSession {
		return entryFor(this.#threads, [reviewId, host, threadId], () => ({
			reviewId,
			threadId,
			editors: new ThreadEditorSession(this.showSaved),
		})).editors;
	}

	draft(
		reviewId: ReviewId | null,
		{ surface, target }: { readonly surface: string; readonly target: string },
	): DraftText {
		return entryFor(
			this.#drafts,
			[reviewId, surface, target],
			() =>
				taken(this.#drafts, [null, surface, target]) ??
				new DraftText(this.showSaved),
		);
	}

	note(reviewId: ReviewId | null, surface: string): ReviewNoteEditorSession {
		return entryFor(this.#notes, [reviewId, surface], () => {
			const begun = taken(this.#notes, [null, surface]);
			return new ReviewNoteEditorSession(
				(target) => this.draft(reviewId, { surface, target }),
				new DraftText(this.showSaved),
				begun?.target ?? null,
			);
		});
	}

	/** Asking for one drops every other with nothing in it, so walking a
	 *  history does not keep one for each commit passed. */
	composer(
		target: ReviewComposerTarget | null,
		reviewId: ReviewId | null,
	): ReviewComposerSession {
		const wanted = [reviewId, target];
		for (const [key, { session }] of this.#composers) {
			if (key !== JSON.stringify(wanted) && session.idle) {
				this.#composers.delete(key);
			}
		}

		return entryFor(this.#composers, wanted, () => {
			const begun = taken(this.#composers, [null, target]);
			return {
				reviewId,
				session: begun?.session ?? new ReviewComposerSession(this.showSaved),
			};
		}).session;
	}

	reconcile({ reviewId, threads, authoritative }: ReviewThreadSnapshot): void {
		if (!authoritative) return;

		for (const [key, session] of this.#threads) {
			if (session.reviewId !== reviewId) continue;

			const thread = threads.find(
				({ id, review_id }) =>
					id === session.threadId && review_id === reviewId,
			);
			if (thread) {
				session.editors.keepReplies(thread.replies);
				continue;
			}

			session.editors.close();
			this.#threads.delete(key);
		}
	}

	captureUpdate(): ReviewUpdateCapture {
		const drafts = [
			...this.#drafts.values(),
			...Array.from(this.#threads.values()).flatMap(
				({ editors }) => editors.drafts,
			),
		];
		const composers = Array.from(this.#composers.values()).filter(
			({ session }) => session.draft.text.length > 0 || session.submitting,
		);
		const generation = JSON.stringify([
			drafts.map((draft) => [draft.revision, draft.text]),
			composers.map(({ session }) => [
				session.target,
				session.draft.revision,
				session.submitting,
			]),
		]);
		const blocker = draftsBlocker(drafts) ?? composersBlocker(composers);
		const open = composers.at(0);

		return {
			generation,
			blocker,
			composer:
				blocker === null && open ? open.session.forUpdate(open.reviewId) : null,
		};
	}
}

function draftsBlocker(drafts: readonly DraftText[]): string | null {
	if (drafts.some((draft) => draft.busy !== null)) {
		return "Wait for the review save to finish before restarting.";
	}

	if (drafts.some((draft) => draft.text.length > 0)) {
		return "Finish or cancel your review note, thread edit or reply before restarting.";
	}

	return null;
}

function composersBlocker(
	composers: readonly ComposerInReview[],
): string | null {
	if (composers.length > 1) {
		return "Finish the multiple open comment drafts before restarting.";
	}

	if (composers.some(({ session }) => session.submitting)) {
		return "Wait for the comment submission to finish.";
	}

	if (
		composers.some(
			({ reviewId, session }) => session.forUpdate(reviewId) === null,
		)
	) {
		return "Finish this comment draft before restarting; its view cannot be restored yet.";
	}

	return null;
}

function taken<Entry>(
	entries: Map<string, Entry>,
	identity: readonly unknown[],
): Entry | undefined {
	const key = JSON.stringify(identity);
	const entry = entries.get(key);
	entries.delete(key);

	return entry;
}

function entryFor<Entry>(
	entries: Map<string, Entry>,
	identity: readonly unknown[],
	create: () => Entry,
): Entry {
	const key = JSON.stringify(identity);
	const existing = entries.get(key);
	if (existing !== undefined) return existing;

	const created = create();
	entries.set(key, created);

	return created;
}
