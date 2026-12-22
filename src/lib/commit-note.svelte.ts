import type { Review } from "./command-replies.js";
import { errorMessage } from "./error-report.js";
import { addCommitThread } from "./review-comment-actions.js";
import type {
	CommentAction,
	ReviewNoteEditorSession,
} from "./review-editors.svelte.js";
import { showToast } from "./toast.svelte.js";

interface CommitNoteView {
	repoPath(): string;
	/** Where the note is being written, which outlives the panel. */
	session(): ReviewNoteEditorSession;
	/** The review a note lands in, whichever one is on show. */
	activeReview(): Review | null;
}

/** The note being written on a whole commit of the review. */
export class CommitNote {
	readonly session: ReviewNoteEditorSession = $derived.by(() =>
		this.view.session(),
	);

	constructor(private readonly view: CommitNoteView) {}

	/** Whether the note joins a batch the user holds, which it cannot be sent
	 *  ahead of. */
	get joinsBatch(): boolean {
		return (this.view.activeReview()?.pending_count ?? 0) > 0;
	}

	isOn(oid: string): boolean {
		return this.session.target === oid;
	}

	open(oid: string): void {
		if (!this.session.saving) this.session.open(oid);
	}

	cancel(): void {
		if (!this.session.saving) this.session.close();
	}

	submit(): Promise<void> {
		return this.#save("submit");
	}

	/** Starts a batch with the note. */
	hold(): Promise<void> {
		return this.#save("hold");
	}

	async #save(
		action: Extract<CommentAction, "submit" | "hold">,
	): Promise<void> {
		const { session } = this;
		const { target, draft } = session;
		if (target === null || !draft.valid || session.saving) return;

		const { revision, text } = draft;
		const held = action === "hold" || this.joinsBatch;
		session.setBusy(action);
		try {
			await addCommitThread(
				this.view.repoPath(),
				target,
				text,
				held ? "hold" : "send",
			);
			const unchanged =
				session.target === target && draft.revision === revision;
			if (unchanged) session.close();
		} catch (error) {
			showToast(errorMessage(error, "Failed to add note"), "error");
		} finally {
			session.setBusy(null);
		}
	}
}
