import type { ComponentProps } from "svelte";
import type CommitDetail from "../commit/CommitDetail.svelte";
import type DiffPanel from "../diff/DiffPanel.svelte";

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
