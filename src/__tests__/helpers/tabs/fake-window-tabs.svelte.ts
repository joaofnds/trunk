import type { MachineGroup } from "../../../lib/tabs/machine-groups.js";
import type { TabInfo } from "../../../lib/tabs/tab-info.js";
import type { TabStrip } from "../../../lib/tabs/tab-strip.js";
import type { ShownTabs } from "../../../lib/tabs/window-tabs.svelte.js";

export interface GivenTabs extends TabStrip<TabInfo> {
	readonly machines: readonly MachineGroup[];
	readonly activeTabId: string;
	readonly editing: string | null;
	readonly isDirty: (tabId: string) => boolean;
}

/** The tabs of a window as given, recording what is asked of them. */
export class FakeWindowTabs implements ShownTabs {
	readonly activated: string[] = [];
	readonly closed: { readonly id: string; readonly forced: boolean }[] = [];
	readonly arranged: TabStrip<TabInfo>[] = [];
	readonly folded: string[] = [];
	readonly ungrouped: string[] = [];
	added = 0;
	editingGroup: string | null;
	#given: GivenTabs;

	constructor(given: GivenTabs) {
		this.#given = $state.raw(given);
		this.editingGroup = $state(given.editing);
	}

	give(changed: Partial<GivenTabs>): void {
		this.#given = { ...this.#given, ...changed };
	}

	get strip(): TabStrip<TabInfo> {
		const { tabs, groups, closed } = this.#given;

		return { tabs, groups, closed };
	}

	get machines(): readonly MachineGroup[] {
		return this.#given.machines;
	}

	get activeId(): string {
		return this.#given.activeTabId;
	}

	isDirty(tabId: string): boolean {
		return this.#given.isDirty(tabId);
	}

	activate(tabId: string): void {
		this.activated.push(tabId);
	}

	add(): void {
		this.added += 1;
	}

	close(id: string): void {
		this.closed.push({ id, forced: false });
	}

	forceClose(id: string): void {
		this.closed.push({ id, forced: true });
	}

	arrange(strip: TabStrip<TabInfo>): void {
		this.arranged.push(strip);
	}

	fold(groupId: string): void {
		this.folded.push(groupId);
	}

	ungroup(groupId: string): void {
		this.ungrouped.push(groupId);
	}

	closeGroup(): void {}

	reopenGroup(): void {}
}
