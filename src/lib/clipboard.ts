import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { nativeMenu } from "./native-menu.js";
import { showToast } from "./toast.svelte.js";

/** Copy a commit SHA to the clipboard and confirm via toast.
 *  Always copies the full oid, even when only a short form is shown on screen. */
export async function copySha(oid: string): Promise<void> {
	await copy({ text: oid, shown: oid.slice(0, 7) });
}

export async function showCopyShaMenu(event: MouseEvent, oid: string) {
	event.preventDefault();
	const { Menu, MenuItem } = await nativeMenu();
	const item = await MenuItem.new({
		text: "Copy SHA",
		action: () => void copySha(oid),
	});
	try {
		const menu = await Menu.new({ items: [item] });
		try {
			await menu.popup();
		} finally {
			await menu.close();
		}
	} finally {
		await item.close();
	}
}

/** Copy `text`, naming it in the toast by `shown`, which defaults to the text itself. */
export async function copyText(text: string, shown = text): Promise<void> {
	await copy({ text, shown });
}

async function copy({
	text,
	shown,
}: {
	text: string;
	shown: string;
}): Promise<void> {
	try {
		await writeText(text);
		showToast(`Copied ${shown}`);
	} catch (err) {
		const message = err instanceof Error ? err.message : String(err);
		showToast(`Failed to copy: ${message}`, "error");
	}
}
