import type {
	Anchor,
	ReviewId,
	Draft as SavedDraft,
} from "../command-replies.js";
import { Draft, type SendAction } from "../draft.svelte.js";
import type { PanelDiffKind } from "../files/diff-kind.js";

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

export type ReviewComposerTarget =
	| NormalCommitComposerTarget
	| NormalWorkingComposerTarget
	| RebaseCommitComposerTarget;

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

export interface ReviewComposerCapture {
	readonly anchor: Anchor;
	readonly cachedExcerpt: string;
	readonly wholeFile: boolean;
}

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

	get restoreSettled(): boolean {
		return this.#restoreSettled;
	}

	get autosavePending(): boolean {
		return this.#autosavePending;
	}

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

	settleAutosave(): Promise<void> {
		this.#autosavePending = false;
		return this.#autosave;
	}

	async discardSaved(remove: () => Promise<void>): Promise<boolean> {
		const { revision } = this.draft;
		await this.settleAutosave();
		if (this.draft.revision !== revision) return false;

		await remove();
		return this.draft.revision === revision;
	}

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
