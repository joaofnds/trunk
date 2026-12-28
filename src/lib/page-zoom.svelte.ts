import { getCurrentWebview } from "@tauri-apps/api/webview";

let level = $state(1);

export function pageZoom(): number {
	return level;
}

export async function setPageZoom(to: number): Promise<void> {
	await getCurrentWebview().setZoom(to);
	level = to;
}
