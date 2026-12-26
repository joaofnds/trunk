import type { Delivery } from "../command-arguments.js";
import { addCommitThread } from "../review/review-comment-actions.js";
import type { ReviewNoteEditorSession } from "../review/review-editors.svelte.js";

interface CommitNoteView {
	repoPath(): string;
	session(): ReviewNoteEditorSession;
}

export class CommitNote {
	readonly session: ReviewNoteEditorSession = $derived.by(() =>
		this.view.session(),
	);

	constructor(private readonly view: CommitNoteView) {}

	isOn(oid: string): boolean {
		return this.session.target === oid;
	}

	open(oid: string): void {
		if (this.session.draft.saving === null) this.session.open(oid);
	}

	cancel(): void {
		if (this.session.draft.saving === null) this.session.draft.close();
	}

	async save(delivery: Delivery): Promise<void> {
		const { target, draft } = this.session;
		if (target === null) return;

		await draft.save(delivery, (text) =>
			addCommitThread(
				this.view.repoPath(),
				{ commitOid: target, text },
				delivery,
			),
		);
	}
}
