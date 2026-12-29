import {
	type CouldNot,
	reportErrorToast,
	showFailure,
} from "../error-report.js";
import { safeInvoke } from "../invoke.js";
import {
	AMEND,
	COMMIT,
	reportWriteFailure,
	type UnconfirmedWrites,
	type Write,
} from "../machines/unconfirmed-writes.svelte.js";
import { splitMessage } from "../message-parts.js";
import { clearErrorToasts } from "../toast.svelte.js";
import { TrunkError } from "../trunk-error.js";
import type { CommitDraft } from "./commit-drafts.js";
import type { CommitFormSession } from "./commit-form-session.svelte.js";
import { saveStash } from "./stash-actions.js";

interface CommitFormSubmissionView {
	repository(): string;
	session(): CommitFormSession;
	readonly unconfirmed: UnconfirmedWrites | undefined;
}

export class CommitFormSubmission {
	constructor(private readonly view: CommitFormSubmissionView) {}

	async send(): Promise<void> {
		const session = this.view.session();
		session.committing = true;
		try {
			const done = await this.#run(session);
			if (!done) return;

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
		const sent = session.draft;
		try {
			await safeInvoke("create_commit", {
				path: this.view.repository(),
				...trimmed(sent),
			});
		} catch (error) {
			this.#reportFailure(COMMIT, error, "Could not commit");
			return false;
		}

		session.clearSent(sent);

		return true;
	}

	async #stash(session: CommitFormSession): Promise<boolean> {
		const subject = session.draft.subject;
		const saved = await saveStash(this.view.repository(), {
			message: subject.trim(),
		});
		if (saved) session.clearSent({ subject });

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
		} catch (error) {
			if (error instanceof TrunkError && error.code === "amend_stale") {
				await this.#aimAgain(error);
			} else {
				this.#reportFailure(AMEND, error, "Could not amend the commit");
			}
			return false;
		}

		amend.clear();

		return true;
	}

	async #amendTarget(): Promise<string | null> {
		try {
			return await this.view.session().amend.target(this.view.repository());
		} catch (error) {
			reportErrorToast(error, "Could not amend the commit");
			return null;
		}
	}

	/** HEAD is not the commit the amend was aimed at. The next Amend goes to
	 *  the commit the toast names, so it replaces only a commit the user was
	 *  told about. */
	async #aimAgain(refusal: TrunkError): Promise<void> {
		const amend = this.view.session().amend;
		const edited = amend.edited;
		const head = await amend
			.aimAtHead(this.view.repository())
			.catch(() => null);

		const next = edited
			? "Amend again to amend it with this message."
			: "The form now shows its message.";
		const message =
			head === null
				? refusal.message
				: `${refusal.message}. HEAD is now "${splitMessage(head.message).summary}". ${next}`;

		showFailure(message, refusal);
	}

	#reportFailure(write: Write, rejection: unknown, fallback: CouldNot): void {
		reportWriteFailure(this.view.unconfirmed, {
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
