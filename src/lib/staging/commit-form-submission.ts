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
	readonly connections: MachineConnections | undefined;
}

export class CommitFormSubmission {
	constructor(private readonly view: CommitFormSubmissionView) {}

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

	async #amendTarget(): Promise<string | null> {
		try {
			return await this.view.session().amend.target(this.view.repository());
		} catch (e) {
			reportErrorToast(e, "Amend failed");
			return null;
		}
	}

	/** HEAD is not the commit the amend was aimed at. The next Amend goes to
	 *  the commit the toast names, so it replaces only a commit the user was
	 *  told about. */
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

	#reportFailure(write: Write, rejection: unknown, fallback: string): void {
		reportWriteFailure(this.view.connections, {
			repoPath: this.view.repository(),
			write,
			rejection,
			fallback,
		});
	}
}

function trimmed({ subject, body }: CommitDraft) {
	return { subject: subject.trim(), body: body.trim() || null };
}

function clearSubject({ draft }: CommitFormSession, sent: string): void {
	if (draft.subject === sent) draft.subject = "";
}
