/**
 * The opener plugin as the drive build sees it: a link the app opens is kept for
 * the agent to read in place of opening in the user's browser. vite.config.ts
 * points the drive build's imports of the plugin here.
 */

export * from "@tauri-apps/plugin-opener";

/** Every link the app opened, oldest first. */
export const openedLinks: string[] = [];

export async function openUrl(url: string | URL): Promise<void> {
	openedLinks.push(String(url));
}
