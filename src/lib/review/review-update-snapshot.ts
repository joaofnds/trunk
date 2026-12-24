import type { ReviewId, UpdatePermit } from "../command-replies.js";
import { invokeForUpdate, safeInvoke } from "../invoke.js";
import {
	readPreference,
	savePreferenceForUpdate,
} from "../settings/preferences.js";
import type { ReviewUpdateComposer } from "./review-composer.svelte.js";
import type { ReviewEditorStore } from "./review-editors.svelte.js";
import { readReviewUpdateSnapshot } from "./saved-review-composer.js";

const snapshotKey = (repoPath: string) => `update_review_composer:${repoPath}`;

/** The comment that was being written when an update restarted the app. */
export async function getReviewUpdateSnapshot(
	repoPath: string,
): Promise<ReviewUpdateComposer | null> {
	return readReviewUpdateSnapshot(await readPreference(snapshotKey(repoPath)));
}

export async function clearReviewUpdateSnapshot(
	repoPath: string,
): Promise<void> {
	await safeInvoke("prefs_set", { key: snapshotKey(repoPath), value: null });
}

export async function flushReviewComposerForUpdate(
	repoPath: string,
	composer: ReviewUpdateComposer | null,
	permit: UpdatePermit,
): Promise<void> {
	if (composer) {
		await invokeForUpdate(permit, "save_draft", {
			path: repoPath,
			text: composer.text,
			anchor: composer.captured.anchor,
			wholeFile: composer.captured.wholeFile,
		});
	}
	await savePreferenceForUpdate(snapshotKey(repoPath), composer, permit);
}

export async function restoreReviewUpdateComposer(
	editors: ReviewEditorStore,
	saved: ReviewUpdateComposer,
	reviewId: ReviewId | null,
): Promise<void> {
	if (!saved.target.filePath)
		throw new Error("The saved comment file is missing.");
	const session = editors.composer(saved.target, reviewId);
	const opened =
		saved.mode === "full-file"
			? session.openFullFile(
					saved.target.filePath,
					saved.captured,
					reviewId,
					saved.target,
				)
			: session.openDiff(saved.captured, reviewId, saved.target);
	if (!opened)
		throw new Error(
			"Finish the open comment before restoring the saved draft.",
		);
	session.draft.text = saved.text;
	await session.restoreDraft(async () => null);
}
