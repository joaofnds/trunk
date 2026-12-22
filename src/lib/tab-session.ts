import { invokeForUpdate, safeInvoke } from "./invoke.js";
import {
	type MachineGroup,
	type MachineMemory,
	NO_MACHINES,
} from "./machine-groups.js";
import { type ClosedGroup, isLaneColor, type TabGroup } from "./tab-groups.js";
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
	saveForUpdate(snapshot: TabSnapshot, permit: string): Promise<void>;
}

const pendingTabSaves = new Set<Promise<void>>();

function isSavedTab(tab: unknown): tab is PersistedTab {
	return (
		tab !== null &&
		typeof tab === "object" &&
		"id" in tab &&
		typeof tab.id === "string" &&
		tab.id !== "" &&
		"repoPath" in tab &&
		(tab.repoPath === null || typeof tab.repoPath === "string") &&
		"repoName" in tab &&
		typeof tab.repoName === "string"
	);
}

function readSavedTabs(value: unknown): PersistedTab[] {
	if (!Array.isArray(value)) return [];
	const ids = new Set<string>();
	return value.filter((tab: unknown): tab is PersistedTab => {
		if (!isSavedTab(tab) || ids.has(tab.id)) return false;
		ids.add(tab.id);
		return true;
	});
}

function isSavedGroup(group: unknown): group is TabGroup {
	return (
		group !== null &&
		typeof group === "object" &&
		"id" in group &&
		typeof group.id === "string" &&
		group.id !== "" &&
		"name" in group &&
		typeof group.name === "string" &&
		"color" in group &&
		isLaneColor(group.color) &&
		"folded" in group &&
		typeof group.folded === "boolean" &&
		"members" in group &&
		Array.isArray(group.members) &&
		group.members.every((member: unknown) => typeof member === "string")
	);
}

/** One list in a saved record, or none when the record holds no list there. */
function savedList(
	value: unknown,
	key: "groups" | "closed" | "ungrouped" | "placed",
): unknown[] {
	if (value === null || typeof value !== "object") return [];

	const list: unknown = Reflect.get(value, key);
	return Array.isArray(list) ? list : [];
}

function readSavedGroups(value: unknown): TabGroup[] {
	const ids = new Set<string>();
	return savedList(value, "groups").filter((group): group is TabGroup => {
		if (!isSavedGroup(group) || ids.has(group.id)) return false;
		ids.add(group.id);
		return true;
	});
}

type SavedClosedGroup = Omit<ClosedGroup<PersistedTab>, "tabs"> & {
	readonly tabs: unknown[];
};

function isSavedClosedGroup(group: unknown): group is SavedClosedGroup {
	return (
		group !== null &&
		typeof group === "object" &&
		"id" in group &&
		typeof group.id === "string" &&
		group.id !== "" &&
		"name" in group &&
		typeof group.name === "string" &&
		"color" in group &&
		isLaneColor(group.color) &&
		"after" in group &&
		(group.after === null || typeof group.after === "string") &&
		"tabs" in group &&
		Array.isArray(group.tabs)
	);
}

/** The closed groups, each without the tabs that will not read. A closed group
 *  left with no tab, or whose id an open group or an earlier closed group
 *  holds, is dropped. */
function readSavedClosedGroups(
	value: unknown,
	groups: readonly TabGroup[],
): ClosedGroup<PersistedTab>[] {
	const ids = new Set(groups.map(({ id }) => id));
	return savedList(value, "closed").flatMap((group) => {
		if (!isSavedClosedGroup(group) || ids.has(group.id)) return [];
		const tabs = readSavedTabs(group.tabs);
		if (tabs.length === 0) return [];

		ids.add(group.id);
		const { id, name, color, after } = group;
		return [{ id, name, color, after, tabs }];
	});
}

function isSavedMachine(entry: unknown): entry is MachineGroup {
	return (
		entry !== null &&
		typeof entry === "object" &&
		"machine" in entry &&
		typeof entry.machine === "string" &&
		entry.machine !== "" &&
		"group" in entry &&
		typeof entry.group === "string" &&
		"color" in entry &&
		isLaneColor(entry.color)
	);
}

function savedNames(value: unknown, key: "ungrouped" | "placed"): string[] {
	return savedList(value, key).filter((name) => typeof name === "string");
}

/** The machine memory under the `tab_groups` key, without the entries that
 *  will not read, or undefined when no version with machine groups saved it. */
function readSavedMachines(value: unknown): MachineMemory | undefined {
	if (value === null || typeof value !== "object") return undefined;
	if (!("machines" in value)) return undefined;

	const saved = value.machines;
	if (saved === null || typeof saved !== "object") return NO_MACHINES;

	const named = new Set<string>();
	const groups = savedList(saved, "groups").filter(
		(entry): entry is MachineGroup => {
			if (!isSavedMachine(entry) || named.has(entry.machine)) return false;
			named.add(entry.machine);
			return true;
		},
	);

	return {
		groups,
		ungrouped: savedNames(saved, "ungrouped"),
		placed: savedNames(saved, "placed"),
	};
}

/** What a newer version saved beside the groups, kept so that a save from
 *  this one does not drop it. */
function readBesideGroups(value: unknown): Record<string, unknown> {
	if (value === null || typeof value !== "object") return {};

	return Object.fromEntries(
		Object.entries(value).filter(
			([key]) => key !== "groups" && key !== "closed" && key !== "machines",
		),
	);
}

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
