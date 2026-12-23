import type { FileDiff } from "../command-replies.js";
import type { ContentMode } from "../types.js";
import type { DiffLayoutProps, ShownRows } from "./diff-layout.svelte.js";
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
	lineIndex: number;
	/** The lines a comment on the selection covers, or null where the
	 *  selection takes no comment. */
	commentCount: number | null;
	/** Presses for the selected lines' history, or null where the diff lists
	 *  none. */
	history: (() => void) | null;
	/** The press that is making the selection is still held. */
	held: boolean;
}

/** What a layout whose hunks can be staged and commented on is given. */
export interface HunkLayoutProps extends DiffLayoutProps {
	context?: HunkContext;
	selectedPath: string | null;
	hunkCommands: HunkCommands;
	/** The lines selected in one of the hunks. */
	selection: SelectedLines;
	/** Where the selection's actions sit, or null while it shows none. */
	selectionActions: SelectionActionsPlace | null;
	isMerge: boolean;
	collapsedFiles: Set<string>;
	onfilecollapsetoggle: (path: string) => void;
}

/** The rows such a layout shows. Each file has a header bar only while several
 *  are shown, since the top bar already names a file shown alone. */
export function hunkLayoutRows(
	{ collapsedFiles, selectedPath }: HunkLayoutProps,
	content: ContentMode,
): ShownRows {
	return {
		content,
		collapsed: collapsedFiles,
		fileHeaders: selectedPath === null,
	};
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
