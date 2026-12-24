import { LogicalPosition } from "@tauri-apps/api/dpi";
import { copyText } from "../clipboard.js";
import { type MenuAction, popupMenu } from "../native-menu.js";

/** One "copy this path" entry in a file row's context menu. */
interface PathMenuEntry {
	readonly text: string;
	readonly value: string;
}

/**
 * The path entries a file row's context menu offers.
 *
 * A renamed row names two files, so it offers both. Offering only the new path
 * makes the menu answer a question the user did not ask: the new path is the
 * one already legible on the row, and the old one is what they need to search
 * history or a build file for.
 */
export function pathMenuEntriesOf({
	repoPath,
	path,
	oldPath,
}: {
	readonly repoPath: string;
	readonly path: string;
	readonly oldPath: string | null;
}): PathMenuEntry[] {
	const entries = [
		{ text: "Copy Relative Path", value: path },
		{ text: "Copy Absolute Path", value: `${repoPath}/${path}` },
	];

	if (oldPath === null) return entries;

	return [
		...entries,
		{ text: "Copy Old Relative Path", value: oldPath },
		{ text: "Copy Old Absolute Path", value: `${repoPath}/${oldPath}` },
	];
}

/** The entry that puts one of a row's paths on the clipboard. */
export function copyEntry({ text, value }: PathMenuEntry): MenuAction {
	return { text, action: () => copyText(value) };
}

/** A keyboard menu opens at its row. A pointer menu uses the native cursor position. */
export function fileMenuPosition(anchor: DOMRect | undefined) {
	return anchor ? new LogicalPosition(anchor.left, anchor.bottom) : undefined;
}

export async function showFilePathMenu({
	repoPath,
	path,
	oldPath = null,
	anchor,
	onfilehistory,
}: {
	repoPath: string;
	path: string;
	oldPath?: string | null;
	anchor: DOMRect | undefined;
	/** Lists the file's changes through its renames. */
	onfilehistory?: (() => void) | undefined;
}) {
	const history: MenuAction[] = onfilehistory
		? [{ text: "Show file history", action: onfilehistory }]
		: [];
	const copies = pathMenuEntriesOf({ repoPath, path, oldPath }).map(copyEntry);

	await popupMenu([[...history, ...copies]], fileMenuPosition(anchor));
}
