import { preference } from "../settings/preferences.js";
import { savedBoolean } from "../settings/saved-values.js";

/** Whether a repository opened on another machine joins that machine's group. */
export const machineGroupingPreference = preference(
	"group_machine_tabs",
	(saved) => savedBoolean(saved, true),
);
