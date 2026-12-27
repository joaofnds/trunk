import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { popupMenu } from "./native-menu.js";
import { shortOid } from "./short-oid.js";
import { showToast } from "./toast.svelte.js";

export async function copySha(oid: string): Promise<void> {
	await copy({ text: oid, shown: shortOid(oid) });
}

export async function showCopyShaMenu(event: MouseEvent, oid: string) {
	event.preventDefault();
	await popupMenu([[{ text: "Copy SHA", action: () => copySha(oid) }]], event);
}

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
		showToast(`Could not copy: ${message}`, "error");
	}
}
