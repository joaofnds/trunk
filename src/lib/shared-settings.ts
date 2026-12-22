import { preference, savedBoolean } from "./preferences.js";
import { sharedPreference } from "./shared-preference.js";

/** Whether the file lists draw folders as a tree. */
export const treeViewPreference = sharedPreference(
	false,
	preference("tree_view_enabled", (saved) => savedBoolean(saved, false)),
);

/** Whether a repository opening on another machine joins that machine's group. */
export const savedMachineGrouping = preference("group_machine_tabs", (saved) =>
	savedBoolean(saved, true),
);
export const machineGroupingPreference = sharedPreference(
	true,
	savedMachineGrouping,
);

/** Whether the recent picker shows the hidden folders of a Mac it browses. */
export const hiddenFoldersPreference = sharedPreference(
	false,
	preference("picker_hidden_folders", (saved) => savedBoolean(saved, false)),
);
