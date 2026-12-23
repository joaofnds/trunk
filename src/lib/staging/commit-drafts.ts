import {
	readPreference,
	readPreferenceForUpdate,
	savedRecord,
	savePreferenceForUpdate,
	writePreference,
} from "../settings/preferences.js";
import { WorkQueue } from "../work-queue.js";

/** A commit message being written. */
export interface CommitDraft {
	subject: string;
	body: string;
}

const DRAFTS_KEY = "commit_drafts";

// One preference holds every repository's draft, so each save must finish
// before the next one reads it.
const drafts = new WorkQueue();

export function getCommitDraft(repoPath: string): Promise<CommitDraft | null> {
	return drafts.run(async () => {
		const saved = savedRecord(await readPreference(DRAFTS_KEY))[repoPath];

		return isCommitDraft(saved) ? saved : null;
	});
}

export function setCommitDraft(
	repoPath: string,
	draft: CommitDraft,
): Promise<void> {
	return drafts.run(async () => {
		const saved = savedRecord(await readPreference(DRAFTS_KEY));
		await writePreference(DRAFTS_KEY, { ...saved, [repoPath]: { ...draft } });
	});
}

export function clearCommitDraft(repoPath: string): Promise<void> {
	return drafts.run(async () => {
		const { [repoPath]: cleared, ...others } = savedRecord(
			await readPreference(DRAFTS_KEY),
		);
		if (cleared === undefined) return;

		await writePreference(DRAFTS_KEY, others);
	});
}

/** Saves the draft of a message under way as an update restarts the app, or
 *  clears it when nothing is written. */
export function flushCommitDraftForUpdate(
	repoPath: string,
	draft: CommitDraft,
	permit: string,
): Promise<void> {
	return drafts.run(async () => {
		const { [repoPath]: before, ...others } = savedRecord(
			await readPreferenceForUpdate(DRAFTS_KEY, permit),
		);
		const written = draft.subject !== "" || draft.body !== "";
		if (!written && before === undefined) return;

		await savePreferenceForUpdate(
			DRAFTS_KEY,
			written ? { ...others, [repoPath]: { ...draft } } : others,
			permit,
		);
	});
}

function isCommitDraft(saved: unknown): saved is CommitDraft {
	return (
		typeof saved === "object" &&
		saved !== null &&
		"subject" in saved &&
		typeof saved.subject === "string" &&
		"body" in saved &&
		typeof saved.body === "string"
	);
}
