import type { UpdatePermit } from "../command-replies.js";
import { invokeForUpdate, safeInvoke } from "../invoke.js";
import type { MachineMemory } from "./machine-groups.js";
import {
	readBesideGroups,
	readSavedClosedGroups,
	readSavedGroups,
	readSavedMachines,
	readSavedTabs,
} from "./saved-tab-records.js";
import type { TabInfo } from "./tab-info.js";
import type { ClosedGroup, TabGroup } from "./tab-strip.js";

export interface TabSnapshot {
	readonly tabs: readonly TabInfo[];
	readonly groups: readonly TabGroup[];
	readonly closed: readonly ClosedGroup<TabInfo>[];
	readonly machines: MachineMemory;
	readonly activeTabId: string;
}

export interface TabSession {
	readonly tabs: readonly TabInfo[];
	readonly groups: readonly TabGroup[];
	readonly closed: readonly ClosedGroup<TabInfo>[];
	/** Undefined when the tabs were saved by a version without machine groups. */
	readonly machines: MachineMemory | undefined;
	readonly activeTabId: string | null;
	save(snapshot: TabSnapshot): Promise<void>;
	saveForUpdate(snapshot: TabSnapshot, permit: UpdatePermit): Promise<void>;
}

export async function openTabSession(): Promise<TabSession> {
	const { writer, tabs, tabGroups, activeTabId } =
		await safeInvoke("prefs_open_tabs");
	const besideGroups = readBesideGroups(tabGroups);
	const groups = readSavedGroups(tabGroups);
	let revision = 0;
	const nextSave = (snapshot: TabSnapshot) => ({
		writer,
		revision: ++revision,
		tabs: snapshot.tabs,
		tabGroups: {
			...besideGroups,
			groups: snapshot.groups,
			closed: snapshot.closed,
			machines: snapshot.machines,
		},
		activeTabId: snapshot.activeTabId,
	});

	return {
		tabs: readSavedTabs(tabs),
		groups,
		closed: readSavedClosedGroups(tabGroups, groups),
		machines: readSavedMachines(tabGroups),
		activeTabId: typeof activeTabId === "string" ? activeTabId : null,
		save: (snapshot) => safeInvoke("prefs_set_tabs", nextSave(snapshot)),
		saveForUpdate: (snapshot, permit) =>
			invokeForUpdate(permit, "prefs_set_tabs", nextSave(snapshot)),
	};
}
