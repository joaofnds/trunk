import type { Review } from "../command-replies.js";
import type { SendAction } from "../draft-text.svelte.js";
import { addCommitThread } from "../review/review-comment-actions.js";
import type { ReviewNoteEditorSession } from "../review/review-editors.svelte.js";

interface CommitNoteView {
	repoPath(): string;
	session(): ReviewNoteEditorSession;
	activeReview(): Review | null;
}

export class CommitNote {
	readonly session: ReviewNoteEditorSession = $derived.by(() =>
		this.view.session(),
	);

	constructor(private readonly view: CommitNoteView) {}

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
		if (this.session.draft.sending === null) this.session.draft.close();
	}

	submit(): Promise<void> {
		return this.#save("submit");
	}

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
