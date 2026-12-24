import {
	gatherMachines,
	type MachineMemory,
	NO_MACHINES,
} from "./machine-groups.js";
import { repositoryPathKey } from "./repository-tabs.svelte.js";
import type { TabSession } from "./tab-session.js";
import type { TabStrip } from "./tab-strip.js";
import { repair } from "./tab-strip-repair.js";
import { createTabId, type PersistedTab, type TabInfo } from "./tab-types.js";

export interface RestoredTabs {
	readonly strip: TabStrip<TabInfo>;
	readonly machines: MachineMemory;
	/** The tab to select, or null when no tab was saved. */
	readonly activeId: string | null;
}

/** The tabs a saved session opens with. Tabs saved before machines had groups
 *  are gathered into them where `grouping` is on. */
export function restoredTabs(
	saved: Omit<TabSession, "save" | "saveForUpdate">,
	grouping: boolean,
): RestoredTabs {
	const strip = repair({
		tabs: onePerRepository(saved.tabs, saved.activeTabId).map(
			({ id, repoPath, repoName, fallback }): TabInfo => ({
				id,
				repoPath,
				repoName,
				...(fallback === true && repoPath === null && { fallback }),
				dirty: false,
			}),
		),
		groups: saved.groups,
		closed: saved.closed.map((group) => ({
			...group,
			tabs: group.tabs.map((tab) => ({ ...tab, dirty: false })),
		})),
	});
	const placed =
		saved.machines === undefined
			? gatherMachines({ strip, memory: NO_MACHINES }, grouping, createTabId)
			: { strip, memory: saved.machines };
	const { tabs } = placed.strip;
	const active = tabs.find(({ id }) => id === saved.activeTabId) ?? tabs[0];

	return {
		strip: placed.strip,
		machines: placed.memory,
		activeId: active?.id ?? null,
	};
}

/** Drops the repeats of a repository, which older versions could save in two
 *  tabs, keeping the selected tab of it over the first. */
function onePerRepository(
	tabs: readonly PersistedTab[],
	activeId: string | null,
): PersistedTab[] {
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
