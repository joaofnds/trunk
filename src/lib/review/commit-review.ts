import type { Thread } from "../command-replies.js";
import type { DraftText } from "../draft-text.svelte.js";
import type { CommentTallies } from "./comment-tallies.js";
import type { ReviewComments } from "./review-comments.svelte.js";
import type { ThreadEditorSession } from "./review-editors.svelte.js";
import type { ReviewFilter } from "./review-filter.js";

/** What a pane on a commit shows of the review, and what it writes notes with. */
export interface CommitReview {
	readonly comments: Pick<ReviewComments, "threads" | "activeReview">;
	readonly filter: ReviewFilter;
	readonly tallies: Pick<CommentTallies, "byFile">;
	readonly commitNoteEditor: (thread: Thread) => ThreadEditorSession;
	/** The note being written on a commit, which goes to the active review. */
	readonly commitNoteDraft: (commitOid: string) => DraftText;
}
