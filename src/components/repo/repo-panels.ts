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
