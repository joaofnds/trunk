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

export class TabArrangement {
	activeId = $state("");
	#tabs = $state<TabInfo[]>([]);
	#groups = $state.raw<readonly TabGroup[]>([]);
	#closed = $state.raw<readonly ClosedGroup<TabInfo>[]>([]);
	#machines = $state.raw<MachineMemory>(NO_MACHINES);
	#groupsMachines = $state(true);
	/** The selected tab stays visible when the user folds away its group and
	 *  no other tab is left to show. */
	#keptVisible: string | null = null;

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

	get machines(): MachineMemory["groups"] {
		return this.#machines.groups;
	}

	find(tabId: string): TabInfo | undefined {
		return this.#tabs.find(({ id }) => id === tabId);
	}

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

	put({ tabs, groups, closed }: TabStrip<TabInfo>): void {
		this.#tabs = [...tabs];
		this.#groups = groups;
		this.#closed = closed;
	}

	arrange(next: TabStrip<TabInfo>): void {
		this.#machines = noteArranged(this.#machines, this.strip, next);
		this.put(next);
	}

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

	placementOf(tabId: string, path: string): Placement {
		return machinePlacement(this.#remembered, tabId, {
			path,
			grouping: this.#groupsMachines,
		});
	}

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
