import type { FileDiff } from "../command-replies.js";
import type { DiffLayoutProps } from "./diff-layout.svelte.js";
import type { HunkCommands } from "./hunk-commands.js";
import type { HunkContext } from "./hunk-context.svelte.js";
import type {
	HunkLinePlace,
	HunkPlace,
	SelectedLines,
} from "./line-selection.svelte.js";

/** The line the selection's actions sit on, which of them the selection
 *  takes, and whether the press that is making the selection is still held. */
export interface SelectionActionsPlace extends HunkPlace {
	readonly lineIndex: number;
	/** The lines a comment on the selection covers, or null where the
	 *  selection takes no comment. */
	readonly commentCount: number | null;
	/** Presses for the selected lines' history, or null where the diff lists
	 *  none. */
	readonly history: (() => void) | null;
	/** The press that is making the selection is still held. */
	readonly held: boolean;
}

/** What the reader has opened and selected in a diff's hunks, and what can be
 *  done to them. */
export interface DiffHunks {
	/** The unchanged lines opened above the hunks, or undefined where the diff
	 *  can open none. */
	readonly context: HunkContext | undefined;
	readonly selection: SelectedLines;
	/** Where the selection's actions sit, or null while it shows none. */
	readonly selectionActions: SelectionActionsPlace | null;
	readonly isMerge: boolean;
	readonly commands: HunkCommands;
}

export interface HunkLayoutProps extends DiffLayoutProps {
	readonly hunks: DiffHunks;
}

/** A line of a hunk with the hunk's lines, as its files hold them now. */
export function hunkLinePlace(
	files: readonly FileDiff[],
	{ path, hunkIndex }: HunkPlace,
	lineIndex: number,
): HunkLinePlace {
	const file = files.find((diff) => diff.path === path);
	return {
		path,
		hunkIndex,
		lineIndex,
		lines: file?.hunks[hunkIndex]?.lines ?? [],
	};
}
