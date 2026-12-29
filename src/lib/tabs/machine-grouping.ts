import { preference } from "../settings/preferences.js";
import { savedBoolean } from "../settings/saved-values.js";

export const machineGroupingPreference = preference(
	"group_machine_tabs",
	(saved) => savedBoolean(saved, { fallback: true }),
);
