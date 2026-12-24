import type { HeadCommitMessage } from "../command-replies.js";
import { safeInvoke } from "../invoke.js";
import { type CommitDraft, NOTHING_WRITTEN } from "./commit-drafts.js";

/** The message an amend is being given, and the commit it is aimed at. */
export class AmendMessage {
	text = $state.raw(NOTHING_WRITTEN);
	/** The message the text was filled with, to tell an edit from it. */
	#filledWith = NOTHING_WRITTEN;
	/** The amend names this commit, and the backend refuses once HEAD is
	 *  another, so a pull or a commit landing meanwhile is never replaced under
	 *  this message. */
	#aimedAt: string | null = null;
	#latestRead = 0;

	/** `showing` says whether the form is in Amend. */
	constructor(private readonly showing: () => boolean) {}

	get edited(): boolean {
		return (
			this.text.subject !== this.#filledWith.subject ||
			this.text.body !== this.#filledWith.body
		);
	}

	/** Aims at HEAD, and shows its message unless the user has edited the text,
	 *  during this read included. Answers HEAD, or null when a later read or
	 *  leaving Amend made this one moot. */
	async aimAtHead(repository: string): Promise<HeadCommitMessage | null> {
		this.#latestRead += 1;
		const read = this.#latestRead;
		const head = await headMessage(repository);
		if (read !== this.#latestRead || !this.showing()) return null;

		this.#aimedAt = head.oid;
		if (!this.edited) {
			this.#fill({ subject: head.subject, body: head.body ?? "" });
		}
		return head;
	}

	/** The commit to amend: HEAD as it is now when no read of it has answered. */
	async target(repository: string): Promise<string> {
		if (this.#aimedAt !== null) return this.#aimedAt;

		const head = await headMessage(repository);
		return head.oid;
	}

	clear(): void {
		this.#fill(NOTHING_WRITTEN);
		this.#aimedAt = null;
	}

	#fill(message: CommitDraft): void {
		this.text = message;
		this.#filledWith = message;
	}
}

function headMessage(repository: string): Promise<HeadCommitMessage> {
	return safeInvoke("get_head_commit_message", { path: repository });
}
