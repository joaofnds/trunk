import { NO_MACHINES } from "../../../lib/tabs/machine-groups.js";
import {
	type RestoredTabs,
	restoredTabs,
} from "../../../lib/tabs/restored-tabs.js";
import type { TabInfo } from "../../../lib/tabs/tab-info.js";

export function savedTab(id: string, repoPath: string | null): TabInfo {
	return { id, repoPath, repoName: id };
}

export function restoredFrom(
	tabs: readonly TabInfo[],
	activeTabId: string | null,
): RestoredTabs {
	return restoredTabs(
		{ tabs, activeTabId, groups: [], closed: [], machines: NO_MACHINES },
		{ grouping: true, newGroupId: () => "new-group" },
	);
}
