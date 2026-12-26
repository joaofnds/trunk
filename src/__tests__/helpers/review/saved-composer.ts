import { assert } from "vitest";
import type { ReviewEditorStore } from "../../../lib/review/review-editors.svelte.js";
import { readReviewUpdateSnapshot } from "../../../lib/review/saved-review-composer.js";

/** The open composer as the next version of the app reads it back from the file an
 *  update leaves. */
export function composerSavedBy(editors: ReviewEditorStore) {
	const saved = readReviewUpdateSnapshot(
		JSON.parse(JSON.stringify(editors.captureUpdate().composer)),
	);
	assert(saved, "no composer was saved");

	return saved;
}
