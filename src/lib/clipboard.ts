import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { popupMenu } from "./native-menu.js";
import { shortOid } from "./short-oid.js";
import { showToast } from "./toast.svelte.js";

/** Copy a commit SHA to the clipboard and confirm via toast.
 *  Always copies the full oid, even when only a short form is shown on screen. */
export async function copySha(oid: string): Promise<void> {
	await copy({ text: oid, shown: shortOid(oid) });
}

export async function showCopyShaMenu(event: MouseEvent, oid: string) {
	event.preventDefault();
	await popupMenu([[{ text: "Copy SHA", action: () => copySha(oid) }]]);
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
		showToast(`Copied ${shown}`, "success");
	} catch (err) {
		const message = err instanceof Error ? err.message : String(err);
		showToast(`Failed to copy: ${message}`, "error");
	}
}
