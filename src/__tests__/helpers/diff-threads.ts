import type { DiffThreads } from "../../lib/diff/diff-threads.js";
import { ALL_THREADS } from "../../lib/review/review-filter.js";
import { ThreadFolds } from "../../lib/review/thread-folds.svelte.js";

/** A diff's review threads, none unless a test names them, with none hidden. */
export function threadsWith(shown: Partial<DiffThreads>): DiffThreads {
	return {
		all: [],
		filter: ALL_THREADS,
		folds: new ThreadFolds(),
		editorFor: undefined,
		...shown,
	};
}
