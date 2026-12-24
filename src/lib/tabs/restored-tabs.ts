import {
	gatherMachines,
	type MachineMemory,
	NO_MACHINES,
} from "./machine-groups.js";
import { repositoryPathKey } from "./repository-tabs.svelte.js";
import type { TabSession } from "./tab-session.js";
import type { TabStrip } from "./tab-strip.js";
import { repair } from "./tab-strip-repair.js";
import type { TabInfo } from "./tab-types.js";

export interface RestoredTabs {
	readonly strip: TabStrip<TabInfo>;
	readonly machines: MachineMemory;
	readonly activeId: string | null;
}

/** Tabs saved before machines had groups are gathered into them where
 *  `grouping` is on. */
export function restoredTabs(
	saved: Omit<TabSession, "save" | "saveForUpdate">,
	grouping: boolean,
	newGroupId: () => string,
): RestoredTabs {
	const strip = repair({
		tabs: onePerRepository(saved.tabs, saved.activeTabId).map(
			({ id, repoPath, repoName, fallback }): TabInfo => ({
				id,
				repoPath,
				repoName,
				...(fallback === true && repoPath === null && { fallback }),
			}),
		),
		groups: saved.groups,
		closed: saved.closed,
	});
	const placed =
		saved.machines === undefined
			? gatherMachines({ strip, memory: NO_MACHINES }, grouping, newGroupId)
			: { strip, memory: saved.machines };
	const { tabs } = placed.strip;
	const active = tabs.find(({ id }) => id === saved.activeTabId) ?? tabs[0];

	return {
		strip: placed.strip,
		machines: placed.memory,
		activeId: active?.id ?? null,
	};
}

/** Older versions could save one repository in two tabs. */
function onePerRepository(
	tabs: readonly TabInfo[],
	activeId: string | null,
): TabInfo[] {
	const active = tabs.find(({ id }) => id === activeId);
	const activeKey = repositoryPathKey(active?.repoPath ?? null);
	const seen = new Set<string>();

	return tabs.filter(({ id, repoPath }) => {
		if (repoPath === null) return true;

		const key = repositoryPathKey(repoPath);
		if (seen.has(key) || (key === activeKey && id !== activeId)) return false;

		seen.add(key);

		return true;
	});
}
