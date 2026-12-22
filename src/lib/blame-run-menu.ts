import type { LineAuthor } from "./line-author.js";
import { type MenuItem, nativeMenu } from "./native-menu.js";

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
	onbefore?: (author: LineAuthor) => void;
}): Promise<void> {
	const api = await nativeMenu();
	const items: MenuItem[] = [];
	try {
		items.push(
			await api.MenuItem.new({
				text: "Show This Change",
				action: () => onopen(change),
			}),
		);
		if (onbefore && change.before !== null)
			items.push(
				await api.MenuItem.new({
					text: "Show File Before This Change",
					action: () => onbefore(change),
				}),
			);

		const menu = await api.Menu.new({ items });
		try {
			await menu.popup();
		} finally {
			await menu.close();
		}
	} finally {
		await Promise.all(items.map((item) => item.close()));
	}
}
