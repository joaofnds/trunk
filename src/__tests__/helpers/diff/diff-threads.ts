import type { DiffThreads } from "../../../lib/diff/diff-threads.js";
import { ReviewEditorStore } from "../../../lib/review/review-editors.svelte.js";
import { ALL_THREADS } from "../../../lib/review/review-filter.js";
import { ThreadFolds } from "../../../lib/review/thread-folds.svelte.js";
import { shownAtOnce } from "../review/shown-at-once.js";

export function threadsWith(shown: Partial<DiffThreads>): DiffThreads {
	const editors = new ReviewEditorStore(shownAtOnce);

	return {
		all: [],
		filter: ALL_THREADS,
		folds: new ThreadFolds(),
		editorFor: (thread) => editors.thread(thread.review_id, "diff", thread.id),
		...shown,
	};
}
