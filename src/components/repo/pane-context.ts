import type { ComponentProps } from "svelte";
import type CommitDetail from "../commit/CommitDetail.svelte";
import type DiffPanel from "../diff/DiffPanel.svelte";

export type CommitDetailContext = Pick<
	ComponentProps<typeof CommitDetail>,
	"ontreeviewtoggle" | "repoPath" | "review" | "treeViewEnabled"
>;

export type DiffContext = Pick<
	ComponentProps<typeof DiffPanel>,
	"contentMode" | "diffPreferences" | "oncontentmodechange" | "repoPath"
>;
