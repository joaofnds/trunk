import { copyText } from "../clipboard.js";
import { type MenuAction, type MenuOpener, popupMenu } from "../native-menu.js";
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

export async function showFilePathMenu({
	repoPath,
	path,
	oldPath = null,
	opener,
	onfilehistory,
}: {
	repoPath: string;
	path: string;
	oldPath?: string | null;
	opener: MenuOpener;
	onfilehistory?: (() => void) | undefined;
}) {
	const history: MenuAction[] = onfilehistory
		? [{ text: "Show file history", action: onfilehistory }]
		: [];
	const copies = pathMenuEntriesOf({ repoPath, path, oldPath }).map(copyEntry);

	await popupMenu([[...history, ...copies]], opener);
}
