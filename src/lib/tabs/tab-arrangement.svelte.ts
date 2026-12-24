import { onMount, untrack } from "svelte";
import { machineGroupingPreference } from "../settings/shared-settings.js";
import {
	type MachineMemory,
	machinePlacement,
	NO_MACHINES,
	noteArranged,
	noteUngrouped,
	type Placement,
	placeOnMachine,
	type RememberedStrip,
	rememberedColors,
} from "./machine-groups.js";
import { activeAfterFold } from "./next-active-tab.js";
import { repositoryPathKey } from "./repository-tabs.svelte.js";
import type { RestoredTabs } from "./restored-tabs.js";
import { addToNewGroup, reveal, toggleFold, ungroup } from "./tab-groups.js";
import type { TabSnapshot } from "./tab-session.js";
import {
	type ClosedGroup,
	groupOf,
	type TabGroup,
	type TabStrip,
} from "./tab-strip.js";
import { repair } from "./tab-strip-repair.js";
import { createTabId, type PersistedTab, type TabInfo } from "./tab-types.js";

/** The window's tabs as the strip shows them: their order, the groups over
 *  them and the selected one. Construct during component initialisation. */
export class TabArrangement {
	activeId = $state("");
	#tabs = $state<TabInfo[]>([]);
	#groups = $state.raw<readonly TabGroup[]>([]);
	#closed = $state.raw<readonly ClosedGroup<TabInfo>[]>([]);
	#machines = $state.raw<MachineMemory>(NO_MACHINES);
	/** Whether a repository on another machine joins that machine's group. */
	#groupsMachines = $state(true);
	/** The selected tab, while the user has folded away the group it is in and
	 *  no other tab is left to show. */
	#keptVisible: string | null = null;

	/** The tabs in their order and the groups over them, the groups kept true to
	 *  the tabs: a closed tab leaves its group, and a group no tab is left in goes. */
	readonly strip: TabStrip<TabInfo> = $derived(
		repair({ tabs: this.#tabs, groups: this.#groups, closed: this.#closed }),
	);

	constructor() {
		// Subscribed for the window's life, since a store read only at an open finds
		// no subscriber left from Settings and starts again from the default.
		onMount(() =>
			machineGroupingPreference.subscribe(({ value }) => {
				this.#groupsMachines = value;
			}),
		);
	}

	get tabs(): readonly TabInfo[] {
		return this.#tabs;
	}

	/** The groups Trunk made for other machines. */
	get machines(): MachineMemory["groups"] {
		return this.#machines.groups;
	}

	find(tabId: string): TabInfo | undefined {
		return this.#tabs.find(({ id }) => id === tabId);
	}

	/** The tab a repository is open in, which is never more than one. */
	showing(path: string): TabInfo | undefined {
		const key = repositoryPathKey(path);
		return this.#tabs.find((tab) => repositoryPathKey(tab.repoPath) === key);
	}

	restore({ strip, machines, activeId }: RestoredTabs): void {
		this.put(strip);
		this.#machines = machines;
		this.activeId = activeId ?? "";
	}

	append(tab: TabInfo): void {
		this.#tabs = [...this.#tabs, tab];
	}

	/** Puts a strip in place that says nothing of where the user wants a tab. */
	put({ tabs, groups, closed }: TabStrip<TabInfo>): void {
		this.#tabs = [...tabs];
		this.#groups = groups;
		this.#closed = closed;
	}

	/** Puts in place a strip the user arranged, which the machines' groups then
	 *  respect. */
	arrange(next: TabStrip<TabInfo>): void {
		this.#machines = noteArranged(this.#machines, this.strip, next);
		this.put(next);
	}

	/** Puts a tab in a new group and returns the group. */
	startGroup(tabId: string): string {
		const groupId = createTabId();
		const colors = rememberedColors(this.#machines);
		this.arrange(addToNewGroup(this.strip, tabId, groupId, colors));

		return groupId;
	}

	ungroup(groupId: string): void {
		this.#machines = noteUngrouped(this.#machines, groupId);
		this.arrange(ungroup(this.strip, groupId));
	}

	/** Folds a group's tabs away, selecting another tab when the selected one
	 *  goes with them, or shows them again. */
	fold(groupId: string): void {
		const group = this.strip.groups.find(({ id }) => id === groupId);
		if (!group) return;

		const next = group.folded
			? this.#activeAfterUnfold(group)
			: activeAfterFold(this.strip, groupId, this.activeId);
		this.#keptVisible = next === null ? this.activeId : null;
		this.arrange(toggleFold(this.strip, groupId));
		if (next !== null) this.activeId = next;
	}

	/** Unfolds the group of a tab that becomes selected, and says whether it
	 *  had to. */
	unfoldSelected(): boolean {
		const { strip, activeId } = this;
		if (
			activeId === this.#keptVisible &&
			groupOf(strip.groups, activeId)?.folded
		)
			return false;

		this.#keptVisible = null;
		const shown = reveal(strip, activeId);
		if (shown === strip) return false;

		untrack(() => this.arrange(shown));

		return true;
	}

	/** Where the machines' groups say a repository opening in a tab goes. */
	placementOf(tabId: string, path: string): Placement {
		return machinePlacement(this.#remembered, tabId, {
			path,
			grouping: this.#groupsMachines,
		});
	}

	/** Moves a tab whose repository just opened to where the machines' groups
	 *  say it goes. */
	place(tabId: string, path: string): void {
		const { strip, memory } = placeOnMachine(
			this.#remembered,
			tabId,
			this.placementOf(tabId, path),
			createTabId,
		);
		this.#machines = memory;
		this.put(strip);
	}

	snapshot(): TabSnapshot {
		return {
			tabs: this.#tabs.map(persisted),
			groups: this.strip.groups,
			closed: this.strip.closed.map((group) => ({
				...group,
				tabs: group.tabs.map(persisted),
			})),
			machines: this.#machines,
			activeTabId: this.activeId,
		};
	}

	get #remembered(): RememberedStrip<TabInfo> {
		return { strip: this.strip, memory: this.#machines };
	}

	/** A group folded with the selected tab in it, for want of another to show,
	 *  unfolds with that tab selected. */
	#activeAfterUnfold(group: TabGroup): string {
		return this.#keptVisible && !group.members.includes(this.activeId)
			? group.members[0]
			: this.activeId;
	}
}

function persisted({
	id,
	repoPath,
	repoName,
	fallback,
}: TabInfo): PersistedTab {
	return { id, repoPath, repoName, ...(fallback && { fallback }) };
}
