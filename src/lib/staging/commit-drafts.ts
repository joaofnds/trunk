import type { UpdatePermit } from "../command-replies.js";
import {
	readPreference,
	readPreferenceForUpdate,
	savePreferenceForUpdate,
	writePreference,
} from "../settings/preferences.js";
import { savedRecord } from "../settings/saved-values.js";
import { WorkQueue } from "../work-queue.js";

export interface CommitDraft {
	readonly subject: string;
	readonly body: string;
}

export const NOTHING_WRITTEN: CommitDraft = { subject: "", body: "" };

const DRAFTS_KEY = "commit_drafts";

// One preference holds every repository's draft, so each save must finish
// before the next one reads it.
const drafts = new WorkQueue();

export function getCommitDraft(repoPath: string): Promise<CommitDraft | null> {
	return drafts.run(async () => {
		const saved = await readPreference(DRAFTS_KEY);
		const every = savedRecord(saved);

		return readDraft(every[repoPath]);
	});
}

export function setCommitDraft(
	repoPath: string,
	draft: CommitDraft,
): Promise<void> {
	return drafts.run(async () => {
		const saved = await readPreference(DRAFTS_KEY);
		const every = savedRecord(saved);

		await writePreference(DRAFTS_KEY, { ...every, [repoPath]: draft });
	});
}

export function clearCommitDraft(repoPath: string): Promise<void> {
	return drafts.run(async () => {
		const saved = await readPreference(DRAFTS_KEY);
		const { [repoPath]: cleared, ...others } = savedRecord(saved);
		if (cleared === undefined) return;

		await writePreference(DRAFTS_KEY, others);
	});
}

export function flushCommitDraftForUpdate(
	repoPath: string,
	draft: CommitDraft,
	permit: UpdatePermit,
): Promise<void> {
	return drafts.run(async () => {
		const saved = await readPreferenceForUpdate(DRAFTS_KEY, permit);
		const { [repoPath]: before, ...others } = savedRecord(saved);
		const written = draft.subject !== "" || draft.body !== "";
		if (!written && before === undefined) return;

		await savePreferenceForUpdate(
			DRAFTS_KEY,
			written ? { ...others, [repoPath]: draft } : others,
			permit,
		);
	});
}

function readDraft(saved: unknown): CommitDraft | null {
	const { subject, body } = savedRecord(saved);
	if (typeof subject !== "string" || typeof body !== "string") return null;

	return { subject, body };
}
