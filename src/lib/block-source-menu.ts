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
	/** Presses for the lines' history, or null where they have none to show. */
	history: (() => void) | null;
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
		if (history !== null)
			items.push(
				await api.MenuItem.new({
					text: "Show history in source",
					action: history,
				}),
			);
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
