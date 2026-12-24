import type { Snippet } from "svelte";
import type { FileDiff, Side } from "../command-replies.js";
import type { LineNumbers } from "../files/shown-file.js";

/** The lines an open comment composer is about. Its card sits under the last
 *  of them, or above the file's first line when it is about the whole file. */
export interface ComposerPlace {
	readonly path: string;
	readonly side: Side;
	readonly startLine: number;
	readonly endLine: number;
	readonly wholeFile: boolean;
}

export type ComposerPlacement = "row" | "block" | "footer";

/** An open draft and the source range it follows through the diff views. */
export interface DiffComposer {
	readonly place: ComposerPlace;
	readonly card: Snippet<[ComposerPlacement]>;
}

/** Whether a line the views draw is the one the composer sits under. */
export function diffHoldsComposer(
	files: readonly FileDiff[],
	place: ComposerPlace,
	collapsed: ReadonlySet<string>,
): boolean {
	return files.some(
		(file) =>
			!collapsed.has(file.path) &&
			(composerOpensAbove(place, file) || composerSitsIn(place, file)),
	);
}

/** Whether the composer is about the whole of `file`, which opens it above the
 *  file's first line. */
export function composerOpensAbove(
	place: ComposerPlace,
	file: FileDiff,
): boolean {
	return (
		place.wholeFile &&
		place.path === file.path &&
		!file.is_binary &&
		file.hunks.length > 0
	);
}

export function composerSitsUnder(
	place: ComposerPlace,
	path: string,
	{ oldLine, newLine }: LineNumbers,
): boolean {
	const line = place.side === "Old" ? oldLine : newLine;
	return !place.wholeFile && place.path === path && place.endLine === line;
}

function composerSitsIn(place: ComposerPlace, file: FileDiff): boolean {
	return file.hunks.some((hunk) =>
		hunk.lines.some((line) =>
			composerSitsUnder(place, file.path, {
				oldLine: line.old_lineno,
				newLine: line.new_lineno,
			}),
		),
	);
}
