export type DiffKind =
	| "commit"
	| "unstaged"
	| "staged"
	| "conflicted"
	| "current_file";

export type PanelDiffKind = Exclude<DiffKind, "conflicted">;
