import type {
	Reply,
	ReplyId,
	ReviewId,
	Thread,
	ThreadId,
} from "../command-replies.js";
import { Draft } from "../draft.svelte.js";
import {
	ReviewComposerSession,
	type ReviewComposerTarget,
	type ReviewUpdateComposer,
} from "./review-composer.svelte.js";

/** What the user is writing on a thread, and how much of it they have unfolded,
 *  on one surface. */
export class ThreadEditorSession {
	readonly rootEdit = new Draft();
	readonly reply = new Draft();
	readonly replyEdit = new Draft();
	readonly drafts: readonly Draft[] = [
		this.rootEdit,
		this.reply,
		this.replyEdit,
	];
	repliesExpanded = $state(false);
	#editedReply = $state<ReplyId | null>(null);

	get editingReplyId(): ReplyId | null {
		return this.replyEdit.editing ? this.#editedReply : null;
	}

	editReply(id: ReplyId, text: string): void {
		if (this.replyEdit.sending !== null) return;

		this.#editedReply = id;
		this.replyEdit.open(text);
	}

	/** Abandons the edit of a reply the thread no longer has. */
	keepReplies(replies: readonly Reply[]): void {
		const edited = this.editingReplyId;
		if (edited !== null && !replies.some(({ id }) => id === edited))
			this.replyEdit.close();
	}

	close(): void {
		for (const draft of this.drafts) draft.close();
		this.repliesExpanded = false;
	}
}

/** A mounted review surface whose same thread needs an independent editor. */
export type ReviewEditorHost = "review-panel" | "commit-notes" | "diff";

/** The note a surface is adding, each target keeping its own unfinished text. */
export class ReviewNoteEditorSession {
	#target = $state<string | null>(null);
	readonly #idle = new Draft();

	constructor(private readonly draftOn: (target: string) => Draft) {}

	/** The commit the note is on, or null while none is being written. */
	get target(): string | null {
		return this.draft.editing ? this.#target : null;
	}

	get draft(): Draft {
		return this.#target === null ? this.#idle : this.draftOn(this.#target);
	}

	open(target: string): void {
		const draft = this.draftOn(target);
		this.#target = target;
		if (!draft.editing) draft.open();
	}
}

/** A successful or failed snapshot of one active review's thread read. */
export interface ReviewThreadSnapshot {
	readonly reviewId: ReviewId | null;
	readonly threads: readonly Thread[];
	readonly authoritative: boolean;
}

export interface ReviewUpdateCapture {
	readonly generation: string;
	readonly blocker: string | null;
	readonly composer: ReviewUpdateComposer | null;
}

interface ThreadSession {
	readonly reviewId: ReviewId | null;
	readonly threadId: ThreadId;
	readonly editors: ThreadEditorSession;
}

/**
 * Everything a repository's tab has unfinished in its reviews. Each key names a
 * review, the thread's own for a thread and the active one for a composer or a
 * note, so a draft written in one review cannot be submitted into another after
 * the active review changes.
 */
export class ReviewEditorStore {
	readonly #threads = new Map<string, ThreadSession>();
	readonly #drafts = new Map<string, Draft>();
	readonly #notes = new Map<string, ReviewNoteEditorSession>();
	readonly #composers = new Map<string, ReviewComposerSession>();

	thread(
		reviewId: ReviewId | null,
		host: ReviewEditorHost,
		threadId: ThreadId,
	): ThreadEditorSession {
		return entryFor(this.#threads, [reviewId, host, threadId], () => ({
			reviewId,
			threadId,
			editors: new ThreadEditorSession(),
		})).editors;
	}

	draft(reviewId: ReviewId | null, surface: string, target: string): Draft {
		return entryFor(
			this.#drafts,
			[reviewId, surface, target],
			() => new Draft(),
		);
	}

	note(reviewId: ReviewId | null, surface: string): ReviewNoteEditorSession {
		return entryFor(
			this.#notes,
			[reviewId, surface],
			() =>
				new ReviewNoteEditorSession((target) =>
					this.draft(reviewId, surface, target),
				),
		);
	}

	/** The composer for a diff. Asking for one drops every other with nothing in
	 *  it, so walking a history does not keep one for each commit passed. */
	composer(
		target: ReviewComposerTarget | null = null,
		reviewId: ReviewId | null = null,
	): ReviewComposerSession {
		const wanted = [reviewId, target];
		for (const [key, session] of this.#composers)
			if (key !== JSON.stringify(wanted) && session.idle)
				this.#composers.delete(key);

		return entryFor(this.#composers, wanted, () => new ReviewComposerSession());
	}

	/** Closes the editors of threads and replies that are gone from a review. */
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

	/** What an update has to save before it restarts the app, and why it cannot
	 *  restart now. */
	captureUpdate(): ReviewUpdateCapture {
		const drafts = [
			...this.#drafts.values(),
			...[...this.#threads.values()].flatMap(({ editors }) => editors.drafts),
		];
		const composers = [...this.#composers.values()].filter(
			(session) => session.draft.text.length > 0 || session.submitting,
		);
		const generation = JSON.stringify([
			drafts.map((draft) => [draft.revision, draft.text]),
			composers.map((session) => [
				session.target,
				session.draft.revision,
				session.submitting,
			]),
		]);
		const blocker = draftsBlocker(drafts) ?? composersBlocker(composers);

		return {
			generation,
			blocker,
			composer: blocker === null ? (composers[0]?.forUpdate() ?? null) : null,
		};
	}
}

function draftsBlocker(drafts: readonly Draft[]): string | null {
	if (drafts.some((draft) => draft.sending !== null))
		return "Wait for the review save to finish before restarting.";
	if (drafts.some((draft) => draft.text.length > 0))
		return "Finish or cancel your review note, thread edit or reply before restarting.";

	return null;
}

function composersBlocker(
	composers: readonly ReviewComposerSession[],
): string | null {
	if (composers.length > 1)
		return "Finish the multiple open comment drafts before restarting.";
	if (composers.some((session) => session.submitting))
		return "Wait for the comment submission to finish.";
	if (composers.some((session) => session.forUpdate() === null))
		return "Finish this comment draft before restarting; its view cannot be restored yet.";

	return null;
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
