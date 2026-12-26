import { ViewSettings } from "../../../lib/view-settings.svelte.js";
import type { PreferencesHost } from "./preferences-host.js";

/** The settings of a window that could not read the one saved under `key`. */
export async function settingsMissing(
	host: PreferencesHost,
	key: string,
): Promise<ViewSettings> {
	const read = host.holdPreference("prefs_get", key);
	const settings = new ViewSettings();
	const loaded = settings.load();
	await read.entered;
	read.reject({ code: "io_error", message: "Could not read preferences" });
	await loaded;

	return settings;
}
