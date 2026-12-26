import { type MenuOpener, popupMenu } from "../native-menu.js";
import { applyStash, dropStash, popStash } from "./stash-actions.js";

export async function showStashMenu(
	repoPath: string,
	{ oid, message }: { readonly oid: string; readonly message: string },
	opener: MenuOpener,
): Promise<void> {
	await popupMenu(
		[
			[
				{ text: "Pop", action: () => popStash(repoPath, { oid }) },
				{ text: "Apply", action: () => applyStash(repoPath, { oid }) },
				{ text: "Drop", action: () => dropStash(repoPath, { oid, message }) },
			],
		],
		opener,
	);
}
