import { ReviewComposerSession } from "../review/review-composer.svelte.js";
import { ThreadEditorSession } from "../review/review-editors.svelte.js";
import type { DiffReview } from "./diff-review.js";

export class NoReview implements DiffReview {
	readonly active = null;
	readonly threads = [];
	readonly filter = "none";
	readonly takesComments = false;
	readonly composer = new ReviewComposerSession(nothingToShow);
	readonly composerTarget = null;
	readonly editorFor = () => new ThreadEditorSession(nothingToShow);
}

function nothingToShow(): Promise<void> {
	return Promise.resolve();
}
