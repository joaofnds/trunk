import { getCurrentWebview } from "@tauri-apps/api/webview";

let level = 1;

/** How many of the window's own units one CSS pixel of the page takes. */
export function pageZoom(): number {
	return level;
}

export async function setPageZoom(to: number): Promise<void> {
	await getCurrentWebview().setZoom(to);
	level = to;
}
