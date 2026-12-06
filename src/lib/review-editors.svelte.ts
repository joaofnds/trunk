import type { PanelDiffKind } from "./comment-matching.js";
import { createDraft, type Draft } from "./draft.svelte.js";
import type { Anchor, Thread } from "./types.js";

/** What a comment editor's host has under way: sending or holding the
 *  comment from submit or Start a batch, or discarding it from Cancel. */
export type CommentAction = "submit" | "hold" | "cancel";

/** The transient editors and reply disclosure for a thread on one surface. */
export interface ThreadEditorSession {
	rootEdit: Draft;
	reply: Draft;
	replyEdit: Draft;
	readonly editingReplyId: string | null;
	readonly rootEditSaving: boolean;
	readonly replySaving: boolean;
	readonly replyBusy: CommentAction | null;
	readonly replyEditSaving: boolean;
	readonly repliesExpanded: boolean;
	setEditingReply(id: string | null): void;
	setRootEditSaving(saving: boolean): void;
	setReplyBusy(action: CommentAction | null): void;
	setReplyEditSaving(saving: boolean): void;
	setRepliesExpanded(expanded: boolean): void;
}

/** A mounted review surface whose same thread needs an independent editor. */
export type ReviewEditorHost = "review-panel" | "commit-notes" | "diff";

/** The target and draft owned by a review panel's add-note composer. */
export interface ReviewNoteEditorSession {
	readonly draft: Draft;
	readonly target: string | null;
	readonly saving: boolean;
	readonly busy: CommentAction | null;
	open(target: string): void;
	close(): void;
	setBusy(action: CommentAction | null): void;
}

export type ReviewComposerMode = "diff" | "full-file";
export type ReviewComposerContext = "normal" | "rebase";

/** The navigation identity that owns one diff composer session. */
type NormalCommitComposerTarget = {
	readonly context: "normal";
	readonly kind: "commit";
	readonly commitOid: string | null;
	readonly compareBaseOid: string | null;
	readonly filePath: string | null;
};

type NormalWorkingComposerTarget = {
	readonly context: "normal";
	readonly kind: Exclude<PanelDiffKind, "commit">;
	readonly commitOid: null;
	readonly compareBaseOid: null;
	readonly filePath: string | null;
};

type RebaseCommitComposerTarget = {
	readonly context: "rebase";
	readonly kind: "commit";
	readonly commitOid: string | null;
	readonly compareBaseOid: null;
	readonly filePath: string | null;
};

export type ReviewComposerTarget =
	| NormalCommitComposerTarget
	| NormalWorkingComposerTarget
	| RebaseCommitComposerTarget;

export function reviewComposerTargetsEqual(
	left: ReviewComposerTarget | null,
	right: ReviewComposerTarget | null,
): boolean {
	return (
		left?.context === right?.context &&
		left?.kind === right?.kind &&
		left?.commitOid === right?.commitOid &&
		left?.compareBaseOid === right?.compareBaseOid &&
		left?.filePath === right?.filePath
	);
}

export interface ReviewComposerCapture {
	readonly anchor: Anchor;
	readonly cachedExcerpt: string;
	/** Opened on the whole file (Comment File) rather than on chosen lines. */
	readonly wholeFile?: boolean;
}

/** A diff composer that survives conditional DiffPanel mounts. */
export interface ReviewComposerSession {
	readonly draft: Draft;
	readonly submitting: boolean;
	readonly busy: CommentAction | null;
	readonly restoreSettled: boolean;
	readonly autosavePending: boolean;
	readonly mode: ReviewComposerMode | null;
	readonly filePath: string | null;
	readonly captured: ReviewComposerCapture | null;
	readonly originatingReviewId: string | null;
	readonly target: ReviewComposerTarget | null;
	/** Seeds an untouched draft once per session, sharing pending reads across mounts. */
	restoreDraft(read: () => Promise<string | null>): Promise<void>;
	markAutosavePending(): void;
	writeAutosave(write: () => Promise<void>): Promise<void>;
	settleAutosave(): Promise<void>;
	openDiff(
		captured: ReviewComposerCapture,
		reviewId: string | null,
		target: ReviewComposerTarget,
	): boolean;
	openFullFile(
		filePath: string,
		captured: ReviewComposerCapture,
		reviewId: string | null,
		target: ReviewComposerTarget,
	): boolean;
	setBusy(action: CommentAction | null): void;
	close(): void;
}

/** A successful or failed snapshot of one active review's thread read. */
export interface ReviewThreadSnapshot {
	readonly reviewId: string | null;
	readonly threads: readonly Thread[];
	readonly authoritative: boolean;
}

/**
 * Repository-tab lifetime for review editors. The key includes a review, the
 * thread's own for a thread and the active one for a composer or a note, so a
 * draft from one review cannot be submitted into another one after switching
 * the active review.
 */
export interface ReviewUpdateComposer {
	readonly target: ReviewComposerTarget;
	readonly captured: ReviewComposerCapture;
	readonly mode: ReviewComposerMode;
	readonly reviewId: string | null;
	readonly text: string;
}

export interface ReviewUpdateCapture {
	readonly generation: string;
	readonly blocker: string | null;
	readonly composer: ReviewUpdateComposer | null;
}

export interface ReviewEditorStore {
	captureUpdate(): ReviewUpdateCapture;
	thread(
		reviewId: string | null,
		host: ReviewEditorHost,
		threadId: string,
	): ThreadEditorSession;
	draft(reviewId: string | null, surface: string, target: string): Draft;
	note(reviewId: string | null, surface: string): ReviewNoteEditorSession;
	composer(
		target?: ReviewComposerTarget,
		reviewId?: string | null,
	): ReviewComposerSession;
	/** Reconciles one authoritative review snapshot and stale replies. */
	reconcile(snapshot: ReviewThreadSnapshot): void;
}

export function createThreadEditorSession(): ThreadEditorSession {
	const state = $state({
		editingReplyId: null as string | null,
		rootEditSaving: false,
		replyBusy: null as CommentAction | null,
		replyEditSaving: false,
		repliesExpanded: false,
	});

	return {
		rootEdit: createDraft(),
		reply: createDraft(),
		replyEdit: createDraft(),
		get editingReplyId() {
			return state.editingReplyId;
		},
		get rootEditSaving() {
			return state.rootEditSaving;
		},
		get replySaving() {
			return state.replyBusy !== null;
		},
		get replyBusy() {
			return state.replyBusy;
		},
		get replyEditSaving() {
			return state.replyEditSaving;
		},
		get repliesExpanded() {
			return state.repliesExpanded;
		},
		setEditingReply(id: string | null) {
			state.editingReplyId = id;
		},
		setRootEditSaving(saving: boolean) {
			state.rootEditSaving = saving;
		},
		setReplyBusy(action: CommentAction | null) {
			state.replyBusy = action;
		},
		setReplyEditSaving(saving: boolean) {
			state.replyEditSaving = saving;
		},
		setRepliesExpanded(expanded: boolean) {
			state.repliesExpanded = expanded;
		},
	};
}

export function createReviewNoteEditorSession(
	getDraft: (target: string) => Draft,
): ReviewNoteEditorSession {
	const state = $state({
		target: null as string | null,
		busy: null as CommentAction | null,
	});
	const idleDraft = createDraft();

	return {
		get draft() {
			return state.target === null ? idleDraft : getDraft(state.target);
		},
		get target() {
			return state.target;
		},
		get saving() {
			return state.busy !== null;
		},
		get busy() {
			return state.busy;
		},
		open(target: string) {
			const draft = getDraft(target);
			state.target = target;
			if (!draft.editing) draft.open();
		},
		close() {
			if (state.target !== null) getDraft(state.target).close();
			state.target = null;
			state.busy = null;
			idleDraft.close();
		},
		setBusy(action: CommentAction | null) {
			state.busy = action;
		},
	};
}

export function createReviewComposerSession(): ReviewComposerSession {
	const state = $state({
		mode: null as ReviewComposerMode | null,
		filePath: null as string | null,
		captured: null as ReviewComposerCapture | null,
		originatingReviewId: null as string | null,
		target: null as ReviewComposerTarget | null,
		busy: null as CommentAction | null,
		restoreSettled: false,
	});
	const draft = createDraft();
	let restoration: Promise<void> | null = null;
	let autosavePending = false;
	let autosaveInFlight = Promise.resolve();

	function open(
		mode: ReviewComposerMode,
		filePath: string | null,
		captured: ReviewComposerCapture,
		reviewId: string | null,
		target: ReviewComposerTarget,
	): boolean {
		if (
			state.target !== null &&
			!reviewComposerTargetsEqual(state.target, target) &&
			draft.editing
		) {
			return false;
		}

		if (
			state.target !== null &&
			!reviewComposerTargetsEqual(state.target, target)
		) {
			draft.close();
		}

		state.mode = mode;
		state.filePath = filePath;
		state.captured = captured;
		state.originatingReviewId = reviewId;
		state.target = target;

		if (!draft.editing) draft.open();
		return true;
	}

	return {
		draft,
		get autosavePending() {
			return autosavePending;
		},
		get restoreSettled() {
			return state.restoreSettled;
		},
		get submitting() {
			return state.busy !== null;
		},
		get busy() {
			return state.busy;
		},
		get mode() {
			return state.mode;
		},
		get filePath() {
			return state.filePath;
		},
		get captured() {
			return state.captured;
		},
		get originatingReviewId() {
			return state.originatingReviewId;
		},
		get target() {
			return state.target;
		},
		restoreDraft(read) {
			if (restoration !== null) return restoration;
			const revision = draft.revision;
			restoration = (async () => {
				try {
					const seed = await read();
					if (
						seed !== null &&
						draft.revision === revision &&
						draft.text === ""
					) {
						draft.text = seed;
					}
				} finally {
					state.restoreSettled = true;
				}
			})();
			return restoration;
		},
		markAutosavePending() {
			autosavePending = true;
		},
		writeAutosave(write) {
			if (autosavePending) {
				autosavePending = false;
				autosaveInFlight = autosaveInFlight.then(write);
			}
			return autosaveInFlight;
		},
		settleAutosave() {
			autosavePending = false;
			return autosaveInFlight;
		},
		openDiff(captured, reviewId, target) {
			return open("diff", null, captured, reviewId, target);
		},
		openFullFile(filePath, captured, reviewId, target) {
			return open("full-file", filePath, captured, reviewId, target);
		},
		setBusy(action) {
			state.busy = action;
		},
		close() {
			autosavePending = false;
			draft.close();
			state.mode = null;
			state.filePath = null;
			state.captured = null;
			state.originatingReviewId = null;
			state.target = null;
		},
	};
}

export function createReviewEditorStore(): ReviewEditorStore {
	interface ThreadSessionEntry {
		reviewId: string | null;
		threadId: string;
		session: ThreadEditorSession;
	}

	const threadSessions = new Map<string, ThreadSessionEntry>();
	const drafts = new Map<string, Draft>();
	const noteSessions = new Map<string, ReviewNoteEditorSession>();
	const composerSessions = new Map<string, ReviewComposerSession>();
	const getDraft = (
		reviewId: string | null,
		surface: string,
		target: string,
	) => {
		const key = JSON.stringify([reviewId, surface, target]);
		let draft = drafts.get(key);
		if (!draft) {
			draft = createDraft();
			drafts.set(key, draft);
		}
		return draft;
	};
	const threadIdentity = (reviewId: string | null, threadId: string) =>
		JSON.stringify([reviewId, threadId]);
	const composerIsIdle = (session: ReviewComposerSession) =>
		session.mode === null && !session.draft.editing && !session.submitting;

	function closeThreadSession(session: ThreadEditorSession): void {
		session.rootEdit.close();
		session.reply.close();
		session.replyEdit.close();
		session.setEditingReply(null);
		session.setRootEditSaving(false);
		session.setReplyBusy(null);
		session.setReplyEditSaving(false);
		session.setRepliesExpanded(false);
	}

	return {
		captureUpdate() {
			const allDrafts = [...drafts.values()];
			for (const { session } of threadSessions.values()) {
				allDrafts.push(session.rootEdit, session.reply, session.replyEdit);
			}
			const composers = [...composerSessions.values()].filter(
				(session) => session.draft.text.length > 0 || session.submitting,
			);
			const generation = JSON.stringify([
				allDrafts.map((draft) => [draft.revision, draft.text]),
				composers.map((session) => [
					session.target,
					session.draft.revision,
					session.submitting,
				]),
			]);
			const blocked = (blocker: string): ReviewUpdateCapture => ({
				generation,
				blocker,
				composer: null,
			});
			if (allDrafts.some((draft) => draft.text.length > 0))
				return blocked(
					"Finish or cancel your review note, thread edit or reply before restarting.",
				);
			if (
				[...threadSessions.values()].some(
					({ session }) =>
						session.rootEditSaving ||
						session.replySaving ||
						session.replyEditSaving,
				) ||
				[...noteSessions.values()].some((session) => session.saving)
			)
				return blocked("Wait for the review save to finish before restarting.");
			if (composers.length > 1)
				return blocked(
					"Finish the multiple open comment drafts before restarting.",
				);
			const session = composers[0];
			if (!session) return { generation, blocker: null, composer: null };
			if (session.submitting)
				return blocked("Wait for the comment submission to finish.");
			if (
				session.target?.context !== "normal" ||
				!session.target.filePath ||
				session.target.compareBaseOid ||
				!session.captured ||
				!session.mode
			)
				return blocked(
					"Finish this comment draft before restarting; its view cannot be restored yet.",
				);

			return {
				generation,
				blocker: null,
				composer: {
					target: { ...session.target },
					captured: {
						...session.captured,
						anchor: { ...session.captured.anchor },
					},
					mode: session.mode,
					reviewId: session.originatingReviewId,
					text: session.draft.text,
				},
			};
		},
		thread(reviewId, host, threadId) {
			const key = JSON.stringify([reviewId, host, threadId]);
			let entry = threadSessions.get(key);
			if (!entry) {
				entry = {
					reviewId,
					threadId,
					session: createThreadEditorSession(),
				};
				threadSessions.set(key, entry);
			}
			return entry.session;
		},
		draft: getDraft,
		note(reviewId, surface) {
			const key = JSON.stringify([reviewId, surface]);
			let session = noteSessions.get(key);
			if (!session) {
				session = createReviewNoteEditorSession((target) =>
					getDraft(reviewId, surface, target),
				);
				noteSessions.set(key, session);
			}
			return session;
		},
		composer(target, reviewId = null) {
			const key = JSON.stringify([reviewId, target ?? null]);
			for (const [existingKey, existing] of composerSessions) {
				if (existingKey !== key && composerIsIdle(existing)) {
					composerSessions.delete(existingKey);
				}
			}
			let session = composerSessions.get(key);
			if (!session) {
				session = createReviewComposerSession();
				composerSessions.set(key, session);
			}
			return session;
		},
		reconcile({ reviewId, threads, authoritative }) {
			if (!authoritative) return;

			const liveThreads = new Map(
				threads.map((thread) => [
					threadIdentity(thread.review_id, thread.id),
					thread,
				]),
			);

			for (const [key, entry] of threadSessions) {
				if (entry.reviewId !== reviewId) continue;

				const thread = liveThreads.get(
					threadIdentity(entry.reviewId, entry.threadId),
				);
				if (!thread) {
					closeThreadSession(entry.session);
					threadSessions.delete(key);
					continue;
				}

				const editingReplyId = entry.session.editingReplyId;
				if (
					editingReplyId !== null &&
					!thread.replies.some((reply) => reply.id === editingReplyId)
				) {
					entry.session.replyEdit.close();
					entry.session.setEditingReply(null);
				}
			}
		},
	};
}
