import type { Review, Thread } from "../command-replies.js";
import type { ReviewComposerTarget } from "../review/composer-target.js";
import type { ReviewComposerSession } from "../review/review-composer.svelte.js";
import type { ThreadEditorSession } from "../review/review-editors.svelte.js";
import type { ReviewFilter } from "../review/review-filter.js";

/** What a review shows in a diff and takes from it. */
export interface DiffReview {
	readonly active: Pick<Review, "id" | "title" | "pending_count"> | null;
	readonly threads: readonly Thread[];
	readonly filter: ReviewFilter;
	readonly takesComments: boolean;
	readonly composer: ReviewComposerSession;
	/** Null where a comment has nothing to attach to. */
	readonly composerTarget: ReviewComposerTarget | null;
	readonly editorFor: (thread: Thread) => ThreadEditorSession;
}
