import type { ComponentProps } from "svelte";
import type CommitDetail from "./CommitDetail.svelte";

/** What the details of every commit in the window take from it. */
export type CommitDetailContext = Pick<
	ComponentProps<typeof CommitDetail>,
	| "activeReviewId"
	| "commentCounts"
	| "commentTallies"
	| "editorDraftFor"
	| "editorSessionForThread"
	| "ontreeviewtoggle"
	| "repoPath"
	| "reviewComments"
	| "reviewFilter"
	| "treeViewEnabled"
>;
