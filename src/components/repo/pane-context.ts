import type { ComponentProps } from "svelte";
import type CommitDetail from "../commit/CommitDetail.svelte";
import type DiffPanel from "../diff/DiffPanel.svelte";

/** What the details of every commit in the window take from it. */
export type CommitDetailContext = Pick<
	ComponentProps<typeof CommitDetail>,
	| "activeReviewId"
	| "commentTallies"
	| "editorDraftFor"
	| "editorSessionForThread"
	| "ontreeviewtoggle"
	| "repoPath"
	| "reviewComments"
	| "reviewFilter"
	| "treeViewEnabled"
>;

/** What every diff in the window takes from it, whichever file it shows. */
export type DiffContext = Pick<
	ComponentProps<typeof DiffPanel>,
	| "activeReview"
	| "activeReviewId"
	| "contentMode"
	| "diffPreferences"
	| "editorSessionForThread"
	| "oncontentmodechange"
	| "reviewFilter"
> & { readonly repoPath: string };
