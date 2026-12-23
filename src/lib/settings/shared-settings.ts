import { preference } from "./preferences.js";
import { savedBoolean } from "./saved-values.js";
import { SharedPreference } from "./shared-preference.js";

/** Whether the file lists draw folders as a tree. */
export const treeViewPreference = new SharedPreference(
	false,
	preference("tree_view_enabled", (saved) => savedBoolean(saved, false)),
);

/** Whether a repository opening on another machine joins that machine's group. */
export const savedMachineGrouping = preference("group_machine_tabs", (saved) =>
	savedBoolean(saved, true),
);
export const machineGroupingPreference = new SharedPreference(
	true,
	savedMachineGrouping,
);

/** Whether the recent picker shows the hidden folders of a Mac it browses. */
export const hiddenFoldersPreference = new SharedPreference(
	false,
	preference("picker_hidden_folders", (saved) => savedBoolean(saved, false)),
);
