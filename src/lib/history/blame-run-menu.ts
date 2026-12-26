import { type MenuAction, type MenuOpener, popupMenu } from "../native-menu.js";
import type { LineAuthor } from "./line-author.js";

export async function showBlameRunMenu({
	opener,
	change,
	onopen,
	onbefore,
}: {
	opener: MenuOpener;
	change: LineAuthor;
	onopen: (author: LineAuthor) => void;
	onbefore: ((author: LineAuthor) => void) | undefined;
}): Promise<void> {
	const entries: MenuAction[] = [
		{ text: "Show This Change", action: () => onopen(change) },
	];
	if (onbefore && change.before !== null) {
		entries.push({
			text: "Show File Before This Change",
			action: () => onbefore(change),
		});
	}

	await popupMenu([entries], opener);
}
