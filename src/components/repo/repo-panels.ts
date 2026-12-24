import type { Component, ComponentProps } from "svelte";
import type CommitDetail from "../commit/CommitDetail.svelte";

export type CommitDetailPanel = Component<ComponentProps<typeof CommitDetail>>;

export const repoPanels = {
	CommitDetail: () => import("../commit/CommitDetail.svelte"),
	ComparePanel: () => import("../commit/ComparePanel.svelte"),
	DiffPanel: () => import("../diff/DiffPanel.svelte"),
	FileVersionView: () => import("../history/FileVersionView.svelte"),
	MergeEditor: () => import("../merge/MergeEditor.svelte"),
	RebaseEditor: () => import("../rebase/RebaseEditor.svelte"),
	ReviewList: () => import("../review/ReviewList.svelte"),
	ReviewPanel: () => import("../review/ReviewPanel.svelte"),
};
