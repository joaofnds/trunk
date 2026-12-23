import { isLaneColor, type LaneColor } from "../lane-color.js";
import { savedRecord, savedStrings } from "../settings/preferences.js";
import type { MachineGroup, MachineMemory } from "./machine-groups.js";
import type { ClosedGroup, TabGroup } from "./tab-strip.js";
import type { PersistedTab } from "./tab-types.js";

// Each list leaves out an entry that will not read, and one that repeats an
// earlier entry, so one damaged entry does not cost the others.

export function readSavedTabs(value: unknown): PersistedTab[] {
	return distinct(savedEntries(value).flatMap(readTab), ({ id }) => id);
}

/** The groups in what is saved under the `tab_groups` key. */
export function readSavedGroups(value: unknown): TabGroup[] {
	const groups = savedEntries(savedRecord(value).groups).flatMap(readGroup);

	return distinct(groups, ({ id }) => id);
}

/** The closed groups under the `tab_groups` key. A closed group left with no
 *  tab, or whose id an open group holds, is dropped too. */
export function readSavedClosedGroups(
	value: unknown,
	open: readonly TabGroup[],
): ClosedGroup<PersistedTab>[] {
	const taken = new Set(open.map(({ id }) => id));
	const closed = savedEntries(savedRecord(value).closed)
		.flatMap(readClosedGroup)
		.filter(({ id, tabs }) => tabs.length > 0 && !taken.has(id));

	return distinct(closed, ({ id }) => id);
}

/** The machine memory under the `tab_groups` key, or undefined when no version
 *  with machine groups saved it. */
export function readSavedMachines(value: unknown): MachineMemory | undefined {
	const saved = savedRecord(value);
	if (!("machines" in saved)) return undefined;

	const { groups, ungrouped, placed } = savedRecord(saved.machines);
	const machines = savedEntries(groups).flatMap(readMachine);

	return {
		groups: distinct(machines, ({ machine }) => machine),
		ungrouped: savedStrings(ungrouped),
		placed: savedStrings(placed),
	};
}

/** What a newer version saved beside the groups, kept so that a save from
 *  this one does not drop it. */
export function readBesideGroups(value: unknown): Record<string, unknown> {
	const { groups, closed, machines, ...beside } = savedRecord(value);

	return beside;
}

function readTab(value: unknown): PersistedTab[] {
	const { id, repoPath, repoName, fallback } = savedRecord(value);
	if (!isName(id) || typeof repoName !== "string") return [];
	if (repoPath !== null && typeof repoPath !== "string") return [];

	const tab = { id, repoPath, repoName };
	return [fallback === true ? { ...tab, fallback } : tab];
}

function readGroup(value: unknown): TabGroup[] {
	const saved = savedRecord(value);
	const label = readLabel(saved);
	const { folded, members } = saved;
	if (label === null || typeof folded !== "boolean") return [];
	if (!isStrings(members)) return [];

	return [{ ...label, folded, members }];
}

function readClosedGroup(value: unknown): ClosedGroup<PersistedTab>[] {
	const saved = savedRecord(value);
	const label = readLabel(saved);
	const { after } = saved;
	if (label === null) return [];
	if (after !== null && typeof after !== "string") return [];

	return [{ ...label, after, tabs: readSavedTabs(saved.tabs) }];
}

function readMachine(value: unknown): MachineGroup[] {
	const { machine, group, color } = savedRecord(value);
	if (!isName(machine) || typeof group !== "string") return [];
	if (!isLaneColor(color)) return [];

	return [{ machine, group, color }];
}

/** What names a group in the strip, open or closed. */
function readLabel(
	saved: Record<string, unknown>,
): { id: string; name: string; color: LaneColor } | null {
	const { id, name, color } = saved;
	if (!isName(id) || typeof name !== "string") return null;
	if (!isLaneColor(color)) return null;

	return { id, name, color };
}

function savedEntries(value: unknown): unknown[] {
	return Array.isArray(value) ? value : [];
}

function isName(value: unknown): value is string {
	return typeof value === "string" && value !== "";
}

function isStrings(value: unknown): value is string[] {
	return (
		Array.isArray(value) && value.every((entry) => typeof entry === "string")
	);
}

function distinct<T>(entries: readonly T[], keyOf: (entry: T) => string): T[] {
	const seen = new Set<string>();

	return entries.filter((entry) => {
		const key = keyOf(entry);
		if (seen.has(key)) return false;

		seen.add(key);
		return true;
	});
}
