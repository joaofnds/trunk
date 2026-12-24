import { AmendMessage } from "./amend-message.svelte.js";
import { type CommitDraft, NOTHING_WRITTEN } from "./commit-drafts.js";

export type CommitFormMode = "commit" | "amend" | "stash";

/** What the commit form holds. The repository's view keeps it, so looking at a
 *  commit, which closes the form, loses none of it, and a commit that lands
 *  meanwhile clears the draft the reopened form shows. */
export class CommitFormSession {
	/** The commit and stash message, which the uncommitted-changes row shows and
	 *  the repository saves. An amend is written apart and never touches it. */
	draft = $state.raw(NOTHING_WRITTEN);
	mode = $state<CommitFormMode>("commit");
	committing = $state(false);
	readonly amend = new AmendMessage(() => this.mode === "amend");

	/** The message the form shows. */
	get message(): CommitDraft {
		return this.mode === "amend" ? this.amend.text : this.draft;
	}

	/** Writes into the message the form shows. */
	write(written: Partial<CommitDraft>): void {
		if (this.mode === "amend") {
			this.amend.text = { ...this.amend.text, ...written };
		} else {
			this.draft = { ...this.draft, ...written };
		}
	}

	/** Takes what was sent out of the draft, except a field edited since. */
	clearSent(sent: Partial<CommitDraft>): void {
		const { subject, body } = this.draft;
		this.draft = {
			subject: subject === sent.subject ? "" : subject,
			body: body === sent.body ? "" : body,
		};
	}
}
