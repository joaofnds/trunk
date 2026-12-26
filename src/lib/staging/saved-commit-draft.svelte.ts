import { onDestroy } from "svelte";
import { errorMessage, reportErrorToast } from "../error-report.js";
import { createOwnedTimer, type OwnedTimer } from "../owned-timer.js";
import {
	type CommitDraft,
	clearCommitDraft,
	getCommitDraft,
	setCommitDraft,
} from "./commit-drafts.js";
import type { CommitFormSession } from "./commit-form-session.svelte.js";

const SAVE_DELAY_MS = 400;

const reportUnsaved = (error: unknown) =>
	reportErrorToast(error, "Could not save commit draft");

interface SavedCommitDraftView {
	readonly repository: () => string;
	readonly form: CommitFormSession;
}

/**
 * Puts the commit message saved for the repository back into the form, once,
 * then saves each edit to it. A form mounted before `loaded` turns true would
 * lose what the user typed into it to the restored message. A message that could
 * not be read is reported, and no edit is saved over it.
 *
 * Construct during component initialisation: an edit not saved yet is saved when
 * the component is destroyed.
 */
export class SavedCommitDraft {
	#loaded = $state(false);
	#error = $state<string | null>(null);
	#unsaved: CommitDraft | null = null;
	readonly #timer: OwnedTimer = createOwnedTimer();
	/** Settles once the saved message is back in the form, or reported lost. */
	readonly restored: Promise<void>;

	constructor(private readonly view: SavedCommitDraftView) {
		this.restored = this.#restore();
		this.#saveEdits();
		onDestroy(() => this.#saveNow());
	}

	get loaded(): boolean {
		return this.#loaded;
	}

	get error(): string | null {
		return this.#error;
	}

	forgetUnsaved(): void {
		this.#timer.cancel();
		this.#unsaved = null;
	}

	async #restore(): Promise<void> {
		const { form, repository } = this.view;
		try {
			const saved = await getCommitDraft(repository());
			if (saved) form.draft = saved;
		} catch (failure) {
			const message = "Could not restore the saved commit draft";
			this.#error = errorMessage(failure, message);
			reportErrorToast(failure, message);
		} finally {
			this.#loaded = true;
		}
	}

	#saveEdits(): void {
		let restoring = true;
		$effect(() => {
			const draft = this.view.form.draft;
			if (!this.#loaded || this.#error !== null) return;

			if (restoring) {
				restoring = false;
				return;
			}

			this.#save(draft);
		});
	}

	#save(draft: CommitDraft): void {
		this.forgetUnsaved();
		if (draft.subject === "" && draft.body === "") {
			void clearCommitDraft(this.view.repository()).catch(reportUnsaved);
			return;
		}

		this.#unsaved = draft;
		this.#timer.arm(() => this.#saveNow(), SAVE_DELAY_MS);
	}

	#saveNow(): void {
		const draft = this.#unsaved;
		this.#unsaved = null;
		if (draft === null) return;

		void setCommitDraft(this.view.repository(), draft).catch(reportUnsaved);
	}
}
