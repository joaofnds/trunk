import type { ReviewId } from "../command-replies.js";
import type { CommentAction } from "./comment-draft.js";
import {
	type ReviewComposerCapture,
	type ReviewComposerMode,
	type ReviewComposerTarget,
	reviewComposerTargetsEqual,
} from "./composer-target.js";
import { DraftText } from "./draft-text.svelte.js";
import type { ReviewUpdateComposer } from "./saved-review-composer.js";

interface OpenComment {
	readonly mode: ReviewComposerMode;
	readonly filePath: string | null;
	readonly captured: ReviewComposerCapture;
	readonly target: ReviewComposerTarget;
}

export class ReviewComposerSession {
	readonly draft: DraftText;
	#comment = $state.raw<OpenComment | null>(null);
	#cancelling = $state(false);
	#restoreSettled = $state(false);
	#restoration: Promise<void> | null = null;
	#autosavePending = false;
	#autosave: Promise<void> = Promise.resolve();

	constructor(showSaved: () => Promise<void>) {
		this.draft = new DraftText(showSaved);
	}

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
