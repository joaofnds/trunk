import type { ReviewId, UpdatePermit } from "../command-replies.js";
import { invokeForUpdate, safeInvoke } from "../invoke.js";
import {
	readPreference,
	savePreferenceForUpdate,
} from "../settings/preferences.js";
import { draftOn } from "./composer-draft.js";
import type { ReviewEditorStore } from "./review-editors.svelte.js";
import type { ReviewUpdateComposer } from "./saved-review-composer.js";
import { readReviewUpdateSnapshot } from "./saved-review-composer.js";

const snapshotKey = (repoPath: string) => `update_review_composer:${repoPath}`;

export async function getReviewUpdateSnapshot(
	repoPath: string,
): Promise<ReviewUpdateComposer | null> {
	const saved = await readPreference(snapshotKey(repoPath));
	return readReviewUpdateSnapshot(saved);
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
			draft: draftOn(composer.target, composer.captured, composer.text),
		});
	}
	await savePreferenceForUpdate(snapshotKey(repoPath), composer, permit);
}

export async function restoreReviewUpdateComposer(
	editors: ReviewEditorStore,
	saved: ReviewUpdateComposer,
	reviewId: ReviewId | null,
): Promise<void> {
	if (!saved.target.filePath) {
		throw new Error("The saved comment file is missing.");
	}

	const session = editors.composer(saved.target, reviewId);
	const opened =
		saved.mode === "full-file"
			? session.openFullFile(
					saved.target.filePath,
					saved.captured,
					saved.target,
				)
			: session.openDiff(saved.captured, saved.target);
	if (!opened) {
		throw new Error(
			"Finish the open comment before restoring the saved draft.",
		);
	}

	session.draft.write(saved.text);
	await session.restoreDraft(async () => null);
}
