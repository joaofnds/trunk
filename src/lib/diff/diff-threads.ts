import type { Thread } from "../command-replies.js";
import type { ThreadEditorSession } from "../review/review-editors.svelte.js";
import type { ReviewFilter } from "../review/review-filter.js";
import type { ThreadFolds } from "../review/thread-folds.svelte.js";

/** The review threads a diff's views draw among its lines. */
export interface DiffThreads {
	readonly all: readonly Thread[];
	readonly filter: ReviewFilter;
	/** Kept outside the views, so a thread stays as the reader left it when the
	 *  diff changes layout. */
	readonly folds: ThreadFolds;
	readonly editorFor: ((thread: Thread) => ThreadEditorSession) | undefined;
}
