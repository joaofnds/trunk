import { preference } from "./preferences.js";
import { savedBoolean } from "./saved-values.js";
import { SharedPreference } from "./shared-preference.js";

export const treeViewPreference = new SharedPreference(
	false,
	preference("tree_view_enabled", (saved) => savedBoolean(saved, false)),
);

export const savedMachineGrouping = preference("group_machine_tabs", (saved) =>
	savedBoolean(saved, true),
);
export const machineGroupingPreference = new SharedPreference(
	true,
	savedMachineGrouping,
);

export const hiddenFoldersPreference = new SharedPreference(
	false,
	preference("picker_hidden_folders", (saved) => savedBoolean(saved, false)),
);
