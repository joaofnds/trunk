import { AmendMessage } from "./amend-message.svelte.js";
import { type CommitDraft, NOTHING_WRITTEN } from "./commit-drafts.js";

export type CommitFormMode = "commit" | "amend" | "stash";

/** What the commit form holds. The repository's view keeps it, so looking at a
 *  commit, which closes the form, loses none of it, and a commit that lands
 *  meanwhile clears the draft the reopened form shows. */
export class CommitFormSession {
	draft = $state.raw(NOTHING_WRITTEN);
	mode = $state<CommitFormMode>("commit");
	committing = $state(false);
	summaryFocused = $state(false);
	readonly amend = new AmendMessage(() => this.mode === "amend");

	get message(): CommitDraft {
		return this.mode === "amend" ? this.amend.text : this.draft;
	}

	/** An amend's summary is another commit's text, so typing it edits no draft. */
	get draftSummaryFocused(): boolean {
		return this.summaryFocused && this.mode !== "amend";
	}

	write(written: Partial<CommitDraft>): void {
		if (this.mode === "amend") {
			this.amend.text = { ...this.amend.text, ...written };
		} else {
			this.draft = { ...this.draft, ...written };
		}
	}

	clearSent(sent: Partial<CommitDraft>): void {
		const { subject, body } = this.draft;
		this.draft = {
			subject: subject === sent.subject ? "" : subject,
			body: body === sent.body ? "" : body,
		};
	}
}
