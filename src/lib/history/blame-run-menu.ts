import { type MenuAction, popupMenu } from "../native-menu.js";
import type { LineAuthor } from "./line-author.js";

/** Shows the actions on a run of the blame column: the change that last
 *  touched its lines, and the file just before that change where the change
 *  had a parent and the caller can show it. The run's credit beside a line
 *  offers the same, while the line leaves it room. */
export async function showBlameRunMenu({
	change,
	onopen,
	onbefore,
}: {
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

	await popupMenu([entries]);
}
