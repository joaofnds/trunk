import type { StagingAction } from "../staging/working-tree-file.js";
import type { HunkPlace } from "./line-selection.svelte.js";

/** What a command on a hunk takes: all of it, or the lines selected in it. */
export type HunkPart = "hunk" | "lines";

/** What the user can do to a hunk of the diff on show. */
export interface HunkCommands {
	/** Whether a change to the file is still under way, which holds back the
	 *  next one. */
	readonly busy: boolean;
	change(action: StagingAction, part: HunkPart, place: HunkPlace): void;
	/** Opens the composer on the lines. */
	comment(part: HunkPart, place: HunkPlace): void;
}
