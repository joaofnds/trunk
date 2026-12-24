import { repositoryPathKey } from "./repository-tabs.svelte.js";
import type { ClosedGroup } from "./tab-strip.js";
import type { TabInfo } from "./tab-types.js";

interface ReopenedTabs {
	/** Every tab of the group, in its order. */
	readonly tabs: readonly TabInfo[];
	/** Those of them that were not open anywhere. */
	readonly fresh: readonly TabInfo[];
}

/** The tabs a closed group comes back as. A repository that `showing` finds
 *  open keeps its tab, since a repository has one tab, and `newId` names every
 *  other one. */
export function reopenedTabs(
	group: ClosedGroup<TabInfo>,
	showing: (path: string) => TabInfo | undefined,
	newId: () => string,
): ReopenedTabs {
	const reopened = new Map<string | null, TabInfo>();
	const fresh: TabInfo[] = [];
	for (const { repoPath, repoName } of group.tabs) {
		const key = repositoryPathKey(repoPath);
		if (reopened.has(key)) continue;

		const open = repoPath ? showing(repoPath) : undefined;
		const tab = open ?? { id: newId(), repoPath, repoName };
		reopened.set(key, tab);
		if (!open) fresh.push(tab);
	}

	return { tabs: Array.from(reopened.values()), fresh };
}
