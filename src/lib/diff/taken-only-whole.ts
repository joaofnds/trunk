import type { FileDiff, FileMode } from "../command-replies.js";
import { isChange } from "./diff-line.js";
import type { HunkPlace } from "./line-selection.svelte.js";

/** What the file is, where the backend refuses the part of its change asked
 *  for: a hunk, or as many of its changed lines as are picked. */
export function takenOnlyWhole(
	file: FileDiff,
	{ hunkIndex }: HunkPlace,
	picked: number,
): string | null {
	if (file.status === "Typechange") return "A file that changed type";

	if (isOnASide(file, "Submodule")) return "A submodule";

	if (!isOnASide(file, "Link") || picked === 0) return null;

	const lines = file.hunks[hunkIndex]?.lines ?? [];

	return picked < lines.filter(isChange).length ? "A symbolic link" : null;
}

function isOnASide(file: FileDiff, mode: FileMode): boolean {
	return file.old_mode === mode || file.new_mode === mode;
}
