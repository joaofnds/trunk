import type {
	Anchor,
	ReviewId,
	Draft as SavedDraft,
} from "../command-replies.js";
import { Draft, type SendAction } from "../draft.svelte.js";
import type { PanelDiffKind } from "../files/diff-kind.js";

/** What a comment editor's host has under way: sending or holding the
 *  comment from submit or Start a batch, or discarding it from Cancel. */
export type CommentAction = SendAction | "cancel";

export type ReviewComposerMode = "diff" | "full-file";

interface NormalCommitComposerTarget {
	readonly context: "normal";
	readonly kind: "commit";
	readonly commitOid: string | null;
	readonly compareBaseOid: string | null;
	readonly filePath: string | null;
}

interface NormalWorkingComposerTarget {
	readonly context: "normal";
	readonly kind: Exclude<PanelDiffKind, "commit">;
	readonly commitOid: null;
	readonly compareBaseOid: null;
	readonly filePath: string | null;
}

interface RebaseCommitComposerTarget {
	readonly context: "rebase";
	readonly kind: "commit";
	readonly commitOid: string | null;
	readonly compareBaseOid: null;
	readonly filePath: string | null;
}

/** The diff a comment is being written on. */
export type ReviewComposerTarget =
	| NormalCommitComposerTarget
	| NormalWorkingComposerTarget
	| RebaseCommitComposerTarget;

/** The target of a comment on the diff of `filePath`, where only a commit's diff
 *  is between `commits`. */
export function diffComposerTarget(
	kind: PanelDiffKind,
	filePath: string | null,
	commits: Pick<NormalCommitComposerTarget, "commitOid" | "compareBaseOid">,
): ReviewComposerTarget {
	return kind === "commit"
		? { context: "normal", kind, ...commits, filePath }
		: {
				context: "normal",
				kind,
				commitOid: null,
				compareBaseOid: null,
				filePath,
			};
}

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

/** The lines a comment is about, taken once as its composer opens. */
export interface ReviewComposerCapture {
	readonly anchor: Anchor;
	readonly cachedExcerpt: string;
	/** Opened on the whole file (Comment File) rather than on chosen lines. */
	readonly wholeFile: boolean;
}

/** Whether a saved draft was written about the captured lines. */
export function isDraftOn(
	{ anchor, whole_file }: SavedDraft,
	captured: ReviewComposerCapture,
): boolean {
	return (
		whole_file === captured.wholeFile &&
		anchor?.commit_oid === captured.anchor.commit_oid &&
		anchor.file_path === captured.anchor.file_path &&
		anchor.source === captured.anchor.source &&
		anchor.side === captured.anchor.side &&
		anchor.start_line === captured.anchor.start_line &&
		anchor.end_line === captured.anchor.end_line
	);
}

/** An unfinished comment as an update stores it, to reopen after the restart. */
export interface ReviewUpdateComposer {
	readonly target: ReviewComposerTarget;
	readonly captured: ReviewComposerCapture;
	readonly mode: ReviewComposerMode;
	/** Text until it matches a review, since the one it names may be gone. */
	readonly reviewId: string | null;
	readonly text: string;
}

interface OpenComment {
	readonly mode: ReviewComposerMode;
	readonly filePath: string | null;
	readonly captured: ReviewComposerCapture;
	readonly reviewId: ReviewId | null;
	readonly target: ReviewComposerTarget;
}

/** The comment being written on a diff, which outlives the panel showing it. */
export class ReviewComposerSession {
	readonly draft = new Draft();
	#comment = $state.raw<OpenComment | null>(null);
	#cancelling = $state(false);
	#restoreSettled = $state(false);
	#restoration: Promise<void> | null = null;
	#autosavePending = false;
	#autosave: Promise<void> = Promise.resolve();

	get mode(): ReviewComposerMode | null {
		return this.#comment?.mode ?? null;
	}

	get filePath(): string | null {
		return this.#comment?.filePath ?? null;
	}

	get captured(): ReviewComposerCapture | null {
		return this.#comment?.captured ?? null;
	}

	/** The review that was active when the comment was opened. */
	get originatingReviewId(): ReviewId | null {
		return this.#comment?.reviewId ?? null;
	}

	get target(): ReviewComposerTarget | null {
		return this.#comment?.target ?? null;
	}

	get busy(): CommentAction | null {
		return this.#cancelling ? "cancel" : this.draft.sending;
	}

	get submitting(): boolean {
		return this.busy !== null;
	}

	get idle(): boolean {
		return this.#comment === null && !this.draft.editing && !this.submitting;
	}

	/** Whether the saved draft has been read, or has failed to be. */
	get restoreSettled(): boolean {
		return this.#restoreSettled;
	}

	get autosavePending(): boolean {
		return this.#autosavePending;
	}

	/** Says whether the comment opened, which text on another diff prevents. */
	openDiff(
		captured: ReviewComposerCapture,
		reviewId: ReviewId | null,
		target: ReviewComposerTarget,
	): boolean {
		return this.#open({
			mode: "diff",
			filePath: null,
			captured,
			reviewId,
			target,
		});
	}

	/** Says whether the comment opened, which text on another diff prevents. */
	openFullFile(
		filePath: string,
		captured: ReviewComposerCapture,
		reviewId: ReviewId | null,
		target: ReviewComposerTarget,
	): boolean {
		return this.#open({
			mode: "full-file",
			filePath,
			captured,
			reviewId,
			target,
		});
	}

	#open(comment: OpenComment): boolean {
		const elsewhere =
			this.#comment !== null &&
			!reviewComposerTargetsEqual(this.#comment.target, comment.target);
		if (elsewhere && this.draft.editing) return false;

		this.#comment = comment;
		if (!this.draft.editing) this.draft.open();
		return true;
	}

	close(): void {
		this.#autosavePending = false;
		this.draft.close();
		this.#comment = null;
	}

	/** Puts the saved text into a draft the user has not touched, once per
	 *  session however many times its composer mounts. */
	restoreDraft(read: () => Promise<string | null>): Promise<void> {
		this.#restoration ??= this.#restore(read);
		return this.#restoration;
	}

	async #restore(read: () => Promise<string | null>): Promise<void> {
		const { revision, text } = this.draft;
		try {
			const saved = await read();
			const untouched = text === "" && this.draft.revision === revision;
			if (saved !== null && untouched) this.draft.text = saved;
		} finally {
			this.#restoreSettled = true;
		}
	}

	markAutosavePending(): void {
		this.#autosavePending = true;
	}

	writeAutosave(write: () => Promise<void>): Promise<void> {
		if (this.#autosavePending) {
			this.#autosavePending = false;
			this.#autosave = this.#autosave.then(write);
		}
		return this.#autosave;
	}

	/** Drops the save still to be made and waits for the one under way. */
	settleAutosave(): Promise<void> {
		this.#autosavePending = false;
		return this.#autosave;
	}

	/** Removes the saved copy of the text once no save can bring it back.
	 *  Resolves to whether the user left the text alone meanwhile. */
	async discardSaved(remove: () => Promise<void>): Promise<boolean> {
		const { revision } = this.draft;
		await this.settleAutosave();
		if (this.draft.revision !== revision) return false;

		await remove();
		return this.draft.revision === revision;
	}

	/** Abandons the text and its saved copy. Resolves to whether the draft
	 *  closed, which text typed meanwhile prevents. */
	async cancel(remove: () => Promise<void>): Promise<boolean> {
		if (this.submitting) return false;

		this.#cancelling = true;
		try {
			const discarded = await this.discardSaved(remove);
			if (discarded) this.draft.close();
			return discarded;
		} finally {
			this.#cancelling = false;
		}
	}

	/** The comment as an update stores it, or null when what it is written on
	 *  cannot be reopened. */
	forUpdate(): ReviewUpdateComposer | null {
		const comment = this.#comment;
		if (
			comment === null ||
			comment.target.context !== "normal" ||
			!comment.target.filePath ||
			comment.target.compareBaseOid
		)
			return null;

		const { target, captured, mode, reviewId } = comment;
		return { target, captured, mode, reviewId, text: this.draft.text };
	}
}
