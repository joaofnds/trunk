import type { StagingAction } from "../staging/working-tree-file.js";
import type { HunkPlace } from "./line-selection.svelte.js";

export type HunkPart = "hunk" | "lines";

export interface HunkCommands {
	readonly busy: boolean;
	change(action: StagingAction, part: HunkPart, place: HunkPlace): void;
	comment(part: HunkPart, place: HunkPlace): void;
}
