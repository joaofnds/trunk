import { onDestroy } from "svelte";
import {
	type CommitDraft,
	clearCommitDraft,
	getCommitDraft,
	setCommitDraft,
} from "./commit-drafts.js";
import type { CommitFormSession } from "./commit-form-session.svelte.js";
import { errorMessage, reportErrorToast } from "./error-report.js";
import { createOwnedTimer } from "./owned-timer.js";

const SAVE_DELAY_MS = 400;

const reportUnsaved = (error: unknown) =>
	reportErrorToast(error, "Could not save commit draft");

interface SavedCommitDraftView {
	readonly repository: () => string;
	readonly form: CommitFormSession;
}

/**
 * Puts the commit message saved for the repository back into `form`, once, then
 * saves each edit to it. A form mounted before `loaded` turns true would lose
 * what the user typed into it to the restored message.
 *
 * Call during component initialisation: an edit not saved yet is saved when the
 * component is destroyed.
 */
export function createSavedCommitDraft({
	repository,
	form,
}: SavedCommitDraftView) {
	const timer = createOwnedTimer();
	let loaded = $state(false);
	let error = $state<string | null>(null);
	let unsaved: CommitDraft | null = null;
	let restoring = true;

	const restored = getCommitDraft(repository())
		.then((saved) => {
			if (saved) {
				form.draftSubject = saved.subject;
				form.draftBody = saved.body;
			}
			loaded = true;
		})
		.catch((failure: unknown) => {
			const message = "Could not restore the saved commit draft";
			error = errorMessage(failure, message);
			reportErrorToast(failure, message);
		});

	$effect(() => {
		const draft = { subject: form.draftSubject, body: form.draftBody };
		if (!loaded) return;
		if (restoring) {
			restoring = false;
			return;
		}

		save(draft);
	});

	function save(draft: CommitDraft) {
		forgetUnsaved();
		if (draft.subject === "" && draft.body === "") {
			void clearCommitDraft(repository()).catch(reportUnsaved);
			return;
		}

		unsaved = draft;
		timer.arm(saveUnsaved, SAVE_DELAY_MS);
	}

	function saveUnsaved() {
		const draft = unsaved;
		unsaved = null;
		if (draft === null) return;

		void setCommitDraft(repository(), draft).catch(reportUnsaved);
	}

	/** Drops the save still waiting, for a caller that writes the draft itself. */
	function forgetUnsaved() {
		timer.cancel();
		unsaved = null;
	}

	onDestroy(saveUnsaved);

	return {
		get loaded() {
			return loaded;
		},
		get error() {
			return error;
		},
		restored,
		forgetUnsaved,
	};
}
