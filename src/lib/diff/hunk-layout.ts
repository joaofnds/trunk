import type { FileDiff } from "../command-replies.js";
import type { DiffLayoutProps } from "./diff-layout.svelte.js";
import type { HunkCommands } from "./hunk-commands.js";
import type { HunkContext } from "./hunk-context.svelte.js";
import type {
	HunkLinePlace,
	HunkPlace,
	SelectedLines,
} from "./line-selection.svelte.js";

export interface SelectionActionsPlace extends HunkPlace {
	readonly lineIndex: number;
	/** The lines a comment on the selection covers, or null where the
	 *  selection takes no comment. */
	readonly commentCount: number | null;
	readonly history: (() => void) | null;
	readonly held: boolean;
}

export interface DiffHunks {
	readonly context: HunkContext | undefined;
	readonly selection: SelectedLines;
	readonly selectionActions: SelectionActionsPlace | null;
	readonly isMerge: boolean;
	readonly commands: HunkCommands;
}

export interface HunkLayoutProps extends DiffLayoutProps {
	readonly hunks: DiffHunks;
}

export function hunkLinePlace(
	file: FileDiff,
	{ path, hunkIndex }: HunkPlace,
	lineIndex: number,
): HunkLinePlace {
	return {
		path,
		hunkIndex,
		lineIndex,
		lines: file.hunks[hunkIndex]?.lines ?? [],
	};
}
