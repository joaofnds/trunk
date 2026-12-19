import type { NoHistory } from "./blame-target.js";
import {
	type MenuItem,
	nativeMenu,
	type PredefinedMenuItem,
} from "./native-menu.js";

/** Shows the actions on the source lines a block of a rendered document shows:
 *  their history and the lines themselves, in the source view. Text the reader
 *  selected keeps its Copy, which the system's menu would have offered. */
export async function showBlockSourceMenu({
	history,
	show,
	copies,
}: {
	/** Lists the lines' history, or says why nothing can yet. */
	history: (() => void) | NoHistory;
	show: () => void;
	/** The reader has selected text to copy. */
	copies: boolean;
}): Promise<void> {
	const api = await nativeMenu();
	const items: (MenuItem | PredefinedMenuItem)[] = [];
	try {
		if (copies) {
			items.push(await api.PredefinedMenuItem.new({ item: "Copy" }));
			items.push(await api.PredefinedMenuItem.new({ item: "Separator" }));
		}
		items.push(await api.MenuItem.new(historyItem(history)));
		items.push(
			await api.MenuItem.new({ text: "Show in source", action: show }),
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

function historyItem(history: (() => void) | NoHistory) {
	switch (history) {
		case "uncommitted":
			return {
				text: "No history until these lines are committed",
				enabled: false,
			};
		case "unread":
			return { text: "Show history in source", enabled: false };
		default:
			return { text: "Show history in source", action: history };
	}
}
