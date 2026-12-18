export const repoPanels = {
	CommitDetail: () => import("./CommitDetail.svelte"),
	ComparePanel: () => import("./ComparePanel.svelte"),
	DiffPanel: () => import("./DiffPanel.svelte"),
	FileVersionView: () => import("./FileVersionView.svelte"),
	MergeEditor: () => import("./MergeEditor.svelte"),
	RebaseEditor: () => import("./RebaseEditor.svelte"),
	ReviewList: () => import("./ReviewList.svelte"),
	ReviewPanel: () => import("./ReviewPanel.svelte"),
};
