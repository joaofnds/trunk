import { reportErrorToast } from "../error-report.js";
import { isTrunkError, safeInvoke, type TrunkError } from "../invoke.js";
import {
	AMEND,
	COMMIT,
	type MachineConnections,
	reportWriteFailure,
	type Write,
} from "../machines/machine-connections.svelte.js";
import { clearErrorToasts } from "../toast.svelte.js";
import type { CommitDraft } from "./commit-drafts.js";
import type { CommitFormSession } from "./commit-form-session.svelte.js";
import { saveStash } from "./stash-actions.js";

interface CommitFormSubmissionView {
	repository(): string;
	session(): CommitFormSession;
	/** Absent where the form is drawn without the app around it. */
	readonly connections: MachineConnections | undefined;
}

/** Commits, amends or stashes what the commit form holds. */
export class CommitFormSubmission {
	constructor(private readonly view: CommitFormSubmissionView) {}

	/** Does what the form's mode says, and returns the form to Commit once it is
	 *  done. A failure is reported and leaves the form as it was. */
	async send(): Promise<void> {
		const session = this.view.session();
		session.committing = true;
		try {
			if (!(await this.#run(session))) return;

			clearErrorToasts();
			session.mode = "commit";
		} finally {
			session.committing = false;
		}
	}

	#run(session: CommitFormSession): Promise<boolean> {
		switch (session.mode) {
			case "commit":
				return this.#commit(session);
			case "amend":
				return this.#amend(session);
			case "stash":
				return this.#stash(session);
		}
	}

	async #commit(session: CommitFormSession): Promise<boolean> {
		const { subject, body } = session.draft;
		try {
			await safeInvoke("create_commit", {
				path: this.view.repository(),
				...trimmed({ subject, body }),
			});
		} catch (e) {
			this.#reportFailure(COMMIT, e, "Commit failed");
			return false;
		}

		clearSubject(session, subject);
		if (session.draft.body === body) session.draft.body = "";
		return true;
	}

	async #stash(session: CommitFormSession): Promise<boolean> {
		const { subject } = session.draft;
		const saved = await saveStash(this.view.repository(), subject.trim());
		if (saved) clearSubject(session, subject);

		return saved;
	}

	async #amend({ amend }: CommitFormSession): Promise<boolean> {
		// An unedited text leaves the message to git, which keeps it byte for
		// byte, where the subject and body it was shown as would rewrap it.
		const message = amend.edited ? trimmed(amend.text) : null;
		const path = this.view.repository();
		const expectedHeadOid = await this.#amendTarget();
		if (expectedHeadOid === null) return false;

		try {
			await safeInvoke("amend_commit", { path, message, expectedHeadOid });
		} catch (e) {
			if (isTrunkError(e) && e.code === "amend_stale") await this.#aimAgain(e);
			else this.#reportFailure(AMEND, e, "Amend failed");
			return false;
		}

		amend.clear();
		return true;
	}

	/** Null when HEAD cannot be read, which it toasts: no amend was sent, so
	 *  nothing says over the repository that one may have been made. */
	async #amendTarget(): Promise<string | null> {
		try {
			return await this.view.session().amend.target(this.view.repository());
		} catch (e) {
			reportErrorToast(e, "Amend failed");
			return null;
		}
	}

	/** HEAD is not the commit the amend was aimed at. The next Amend goes to the
	 *  commit HEAD is now, and the toast names it, so it replaces only a commit
	 *  the user was told about: under its own message when the text was not
	 *  edited, or under the edits when it was. */
	async #aimAgain(refusal: TrunkError): Promise<void> {
		const { amend } = this.view.session();
		const { edited } = amend;
		const head = await amend
			.aimAtHead(this.view.repository())
			.catch(() => null);
		const next = edited
			? "Amend again to amend it with this message."
			: "The form now shows its message.";
		const message =
			head === null
				? refusal.message
				: `${refusal.message}. HEAD is now "${head.subject}". ${next}`;
		reportErrorToast({ ...refusal, message }, "Amend failed");
	}

	#reportFailure(write: Write, failure: unknown, fallback: string): void {
		const { connections } = this.view;
		const path = this.view.repository();
		reportWriteFailure(connections, path, write, failure, fallback);
	}
}

function trimmed({ subject, body }: CommitDraft) {
	return { subject: subject.trim(), body: body.trim() || null };
}

/** Clears the subject that was sent, and leaves one typed since. */
function clearSubject({ draft }: CommitFormSession, sent: string): void {
	if (draft.subject === sent) draft.subject = "";
}
