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
import type { ClosedGroup, TabGroup } from "./tab-strip.js";
import type { PersistedTab } from "./tab-types.js";

export interface TabSnapshot {
	readonly tabs: PersistedTab[];
	readonly groups: readonly TabGroup[];
	readonly closed: readonly ClosedGroup<PersistedTab>[];
	readonly machines: MachineMemory;
	readonly activeTabId: string;
}

export interface TabSession {
	readonly tabs: PersistedTab[];
	readonly groups: readonly TabGroup[];
	readonly closed: readonly ClosedGroup<PersistedTab>[];
	/** What was remembered of the machines' groups, or undefined when the tabs
	 *  were saved by a version without machine groups. */
	readonly machines: MachineMemory | undefined;
	readonly activeTabId: string | null;
	save(snapshot: TabSnapshot): Promise<void>;
	/** Saves while an update holds every other save back. */
	saveForUpdate(snapshot: TabSnapshot, permit: UpdatePermit): Promise<void>;
}

const pendingTabSaves = new Set<Promise<void>>();

export async function openTabSession(): Promise<TabSession> {
	// A remount can start while the previous App still has a save crossing IPC.
	if (pendingTabSaves.size > 0) await Promise.allSettled(pendingTabSaves);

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
		save: (snapshot) =>
			crossing(safeInvoke("prefs_set_tabs", nextSave(snapshot))),
		saveForUpdate: (snapshot, permit) =>
			crossing(invokeForUpdate(permit, "prefs_set_tabs", nextSave(snapshot))),
	};
}

/** Holds a save as pending until it lands, for the next session to wait for. */
async function crossing(save: Promise<void>): Promise<void> {
	pendingTabSaves.add(save);
	try {
		await save;
	} finally {
		pendingTabSaves.delete(save);
	}
}
