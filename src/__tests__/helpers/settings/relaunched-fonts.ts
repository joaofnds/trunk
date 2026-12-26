import { setImmediate } from "node:timers/promises";
import { loadFonts } from "../../../lib/settings/font-settings.js";
import { setPageFonts } from "../../../lib/settings/page-fonts.svelte.js";

export async function relaunchFonts(): Promise<void> {
	await setImmediate();
	setPageFonts({});
	await loadFonts();
}
