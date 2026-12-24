import type { Snippet } from "svelte";
import type { FileDiff, Side } from "../command-replies.js";
import type { LineNumbers } from "../files/shown-file.js";

export interface ComposerPlace {
	readonly path: string;
	readonly side: Side;
	readonly startLine: number;
	readonly endLine: number;
	readonly wholeFile: boolean;
}

export type ComposerPlacement = "row" | "block" | "footer";

export interface DiffComposer {
	readonly place: ComposerPlace;
	readonly card: Snippet<[ComposerPlacement]>;
}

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
