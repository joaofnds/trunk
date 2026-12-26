import type { Delivery } from "../command-arguments.js";
import type { Draft, ReviewId } from "../command-replies.js";
import { DraftText } from "../draft-text.svelte.js";
import type { PanelDiffKind } from "../files/diff-kind.js";
import type { CapturedLines } from "./diff-anchor.js";

export type CommentAction = Delivery | "cancel";

/** What a comment editor writes into. */
export interface CommentDraft {
	readonly text: string;
	readonly busy: CommentAction | null;
	readonly savable: boolean;
	readonly write: (text: string) => void;
}

export type ReviewComposerMode = "diff" | "full-file";

interface NormalCommitComposerTarget {
	readonly context: "normal";
	readonly kind: "commit";
	readonly commitOid: string;
	readonly filePath: string | null;
}

interface NormalWorkingComposerTarget {
	readonly context: "normal";
	readonly kind: Exclude<PanelDiffKind, "commit">;
	readonly commitOid: null;
	readonly filePath: string | null;
}

interface RebaseCommitComposerTarget {
	readonly context: "rebase";
	readonly kind: "commit";
	readonly commitOid: string;
	readonly filePath: string | null;
}

export type ReviewComposerTarget =
	| NormalCommitComposerTarget
	| NormalWorkingComposerTarget
	| RebaseCommitComposerTarget;

/** Null for a commit that has not loaded. */
export function diffComposerTarget({
	kind,
	commitOid,
	filePath,
}: {
	readonly kind: PanelDiffKind;
	readonly commitOid: string | null;
	readonly filePath: string | null;
}): ReviewComposerTarget | null {
	if (kind !== "commit") {
		return { context: "normal", kind, commitOid: null, filePath };
	}

	if (commitOid === null) return null;

	return { context: "normal", kind, commitOid, filePath };
}

export function reviewComposerTargetsEqual(
	left: ReviewComposerTarget | null,
	right: ReviewComposerTarget | null,
): boolean {
	return (
		left?.context === right?.context &&
		left?.kind === right?.kind &&
		left?.commitOid === right?.commitOid &&
		left?.filePath === right?.filePath
	);
}

export interface ReviewComposerCapture extends CapturedLines {
	readonly wholeFile: boolean;
}

export function isDraftOn(
	draft: Draft,
	target: ReviewComposerTarget,
	captured: ReviewComposerCapture,
): boolean {
	return (
		draft.commit_oid === target.commitOid && isDraftOnLines(draft, captured)
	);
}

export function isDraftOnLines(
	{ lines, whole_file }: Draft,
	captured: ReviewComposerCapture,
): boolean {
	return (
		whole_file === captured.wholeFile &&
		lines.file_path === captured.lines.file_path &&
		lines.source === captured.lines.source &&
		lines.side === captured.lines.side &&
		lines.start_line === captured.lines.start_line &&
		lines.end_line === captured.lines.end_line
	);
}

export function draftOn(
	target: ReviewComposerTarget,
	{ lines, wholeFile }: ReviewComposerCapture,
	text: string,
): Draft {
	return { text, commit_oid: target.commitOid, lines, whole_file: wholeFile };
}

export interface ReviewUpdateComposer {
	readonly target: ReviewComposerTarget;
	readonly captured: ReviewComposerCapture;
	readonly mode: ReviewComposerMode;
	/** Text until it matches a review, since the one it names may be gone. */
	readonly reviewId: string | null;
	readonly text: string;
}

export function mayLandIn(
	begunIn: string | null,
	active: ReviewId | null,
): boolean {
	return begunIn === null || begunIn === active;
}

interface OpenComment {
	readonly mode: ReviewComposerMode;
	readonly filePath: string | null;
	readonly captured: ReviewComposerCapture;
	readonly target: ReviewComposerTarget;
}

export class ReviewComposerSession {
	readonly draft = new DraftText();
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

	get target(): ReviewComposerTarget | null {
		return this.#comment?.target ?? null;
	}

	get busy(): CommentAction | null {
		return this.#cancelling ? "cancel" : this.draft.busy;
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
		target: ReviewComposerTarget,
	): boolean {
		return this.#open({ mode: "diff", filePath: null, captured, target });
	}

	openFullFile(
		filePath: string,
		captured: ReviewComposerCapture,
		target: ReviewComposerTarget,
	): boolean {
		return this.#open({ mode: "full-file", filePath, captured, target });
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

	recapture(captured: ReviewComposerCapture): void {
		if (this.#comment !== null) this.#comment = { ...this.#comment, captured };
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
			if (saved !== null && untouched) this.draft.write(saved);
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
		const revision = this.draft.revision;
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

	forUpdate(reviewId: ReviewId | null): ReviewUpdateComposer | null {
		const comment = this.#comment;
		if (
			comment === null ||
			comment.target.context !== "normal" ||
			!comment.target.filePath
		) {
			return null;
		}

		const { target, captured, mode } = comment;
		return { target, captured, mode, reviewId, text: this.draft.text };
	}
}
