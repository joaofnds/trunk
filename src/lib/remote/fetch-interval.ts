import { preference } from "../settings/preferences.js";

export const DEFAULT_FETCH_INTERVAL_MS = 60 * 1000;

/** How often an open repository is fetched in the background, never when 0.
 *  No control changes it yet, only the preferences file. */
export const fetchIntervalPreference = preference(
	"fetch_interval_ms",
	(saved) =>
		typeof saved === "number" && Number.isFinite(saved)
			? Math.max(0, Math.floor(saved))
			: DEFAULT_FETCH_INTERVAL_MS,
);
