import { copyText } from "../clipboard.js";
import { type MenuAction, type MenuOpener, popupMenu } from "../native-menu.js";
import { absolutePath } from "../path.js";
import { displayPath, type FileKey } from "./file-status.js";

interface PathMenuEntry {
	readonly text: string;
	readonly value: string;
}

export function pathMenuEntriesOf({
	repoPath,
	path: key,
	oldPath,
}: {
	readonly repoPath: string;
	readonly path: FileKey;
	readonly oldPath: string | null;
}): PathMenuEntry[] {
	const path = displayPath(key);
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

export async function showFilePathMenu({
	repoPath,
	path,
	oldPath,
	opener,
	onfilehistory,
}: {
	repoPath: string;
	path: FileKey;
	oldPath: string | null;
	opener: MenuOpener;
	onfilehistory: (() => void) | null;
}) {
	const history: MenuAction[] = onfilehistory
		? [{ text: "Show File History", action: onfilehistory }]
		: [];
	const copies = pathMenuEntriesOf({ repoPath, path, oldPath }).map(copyEntry);

	await popupMenu([[...history, ...copies]], opener);
}
