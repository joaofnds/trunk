import type { Review } from "../command-replies.js";
import type { SendAction } from "../draft.svelte.js";
import { addCommitThread } from "../review/review-comment-actions.js";
import type { ReviewNoteEditorSession } from "../review/review-editors.svelte.js";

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
		if (this.session.draft.sending === null) this.session.open(oid);
	}

	cancel(): void {
		const { draft } = this.session;
		if (draft.sending === null) draft.close();
	}

	submit(): Promise<void> {
		return this.#save("submit");
	}

	/** Starts a batch with the note. */
	hold(): Promise<void> {
		return this.#save("hold");
	}

	async #save(action: SendAction): Promise<void> {
		const { target, draft } = this.session;
		if (target === null) return;

		const held = action === "hold" || this.joinsBatch;
		await draft.send(action, (text) =>
			addCommitThread(
				this.view.repoPath(),
				{ commitOid: target, text },
				held ? "hold" : "send",
			),
		);
	}
}
