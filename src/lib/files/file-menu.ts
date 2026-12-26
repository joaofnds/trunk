import { LogicalPosition } from "@tauri-apps/api/dpi";
import { copyText } from "../clipboard.js";
import { type MenuAction, popupMenu } from "../native-menu.js";
import { absolutePath } from "../path.js";

interface PathMenuEntry {
	readonly text: string;
	readonly value: string;
}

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
		{ text: "Copy Absolute Path", value: absolutePath({ repoPath, path }) },
	];

	if (oldPath === null) return entries;

	return [
		...entries,
		{ text: "Copy Old Relative Path", value: oldPath },
		{
			text: "Copy Old Absolute Path",
			value: absolutePath({ repoPath, path: oldPath }),
		},
	];
}

export function copyEntry({ text, value }: PathMenuEntry): MenuAction {
	return { text, action: () => copyText(value) };
}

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
	onfilehistory?: (() => void) | undefined;
}) {
	const history: MenuAction[] = onfilehistory
		? [{ text: "Show file history", action: onfilehistory }]
		: [];
	const copies = pathMenuEntriesOf({ repoPath, path, oldPath }).map(copyEntry);

	await popupMenu([[...history, ...copies]], fileMenuPosition(anchor));
}
