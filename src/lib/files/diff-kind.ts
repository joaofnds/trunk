export type DiffKind =
	| "commit"
	| "unstaged"
	| "staged"
	| "conflicted"
	| "current_file";

/** A conflicted file goes to MergeEditor instead. */
export type PanelDiffKind = Exclude<DiffKind, "conflicted">;
