import {
	type Gathering,
	gatherMachines,
	type MachineMemory,
	NO_MACHINES,
} from "./machine-groups.js";
import { repositoryPathKey } from "./repository-tabs.svelte.js";
import type { TabInfo } from "./tab-info.js";
import type { TabSession } from "./tab-session.js";
import type { TabStrip } from "./tab-strip.js";
import { repair } from "./tab-strip-repair.js";

export interface RestoredTabs {
	readonly strip: TabStrip<TabInfo>;
	readonly machines: MachineMemory;
	readonly activeId: string | null;
}

/** Tabs saved before machines had groups are gathered into them where
 *  `grouping` is on. */
export function restoredTabs(
	saved: Omit<TabSession, "save" | "saveForUpdate">,
	gathering: Gathering,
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
			? gatherMachines({ strip, memory: NO_MACHINES }, gathering)
			: { strip, memory: saved.machines };
	const active =
		placed.strip.tabs.find(({ id }) => id === saved.activeTabId) ??
		placed.strip.tabs[0];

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

	const kept: TabInfo[] = [];
	for (const tab of tabs) {
		if (tab.repoPath === null) {
			kept.push(tab);
			continue;
		}

		const key = repositoryPathKey(tab.repoPath);
		if (seen.has(key) || (key === activeKey && tab.id !== activeId)) continue;

		seen.add(key);
		kept.push(tab);
	}

	return kept;
}
