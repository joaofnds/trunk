import type { LaneColor } from "../lane-color.js";
import { machineOf } from "../path.js";
import {
	addToGroup,
	addToNewGroup,
	newGroupColor,
	recolorGroup,
	removeFromGroup,
	renameGroup,
	reveal,
} from "./tab-groups.js";
import { groupOf, type TabStrip } from "./tab-strip.js";

interface Identified {
	readonly id: string;
}

/** The group Trunk made for a machine's repositories, and the color the
 *  machine keeps once that group is gone. */
export interface MachineGroup {
	readonly machine: string;
	readonly group: string;
	readonly color: LaneColor;
}

/** What Trunk remembers of the machines' groups and of the user's say over
 *  them. */
export interface MachineMemory {
	readonly groups: readonly MachineGroup[];
	/** The machines whose group the user ungrouped, which get no group again. */
	readonly ungrouped: readonly string[];
	/** The repositories the user moved out of their machine's group, which
	 *  open where they are put. */
	readonly placed: readonly string[];
}

export const NO_MACHINES: MachineMemory = {
	groups: [],
	ungrouped: [],
	placed: [],
};

export type Placement =
	| { readonly kind: "stay" }
	| { readonly kind: "leave" }
	| { readonly kind: "join"; readonly group: string }
	| { readonly kind: "reopen"; readonly group: string }
	| { readonly kind: "make"; readonly machine: string };

/** A repository opening in a tab, and whether the setting that groups each
 *  machine's tabs is on. */
export interface Opening {
	readonly path: string;
	readonly grouping: boolean;
}

/** Where a tab goes once a repository opens in it: into its machine's group,
 *  which is made, reopened or joined, or out of the group of the machine it
 *  showed before, unless the user's arrangement says it stays. */
export function machinePlacement<T extends Identified>(
	strip: TabStrip<T>,
	memory: MachineMemory,
	tabId: string,
	opening: Opening,
): Placement {
	const current = groupOf(strip.groups, tabId);
	const currentMachine =
		current && memory.groups.find(({ group }) => group === current.id);
	if (current !== undefined && !currentMachine) return { kind: "stay" };

	const machine = machineOf(opening.path);
	if (currentMachine && currentMachine.machine === machine) {
		return { kind: "stay" };
	}

	const wanted =
		machine !== null &&
		opening.grouping &&
		!memory.ungrouped.includes(machine) &&
		!memory.placed.includes(opening.path);
	if (machine === null || !wanted) {
		return currentMachine ? { kind: "leave" } : { kind: "stay" };
	}

	const known = memory.groups.find((entry) => entry.machine === machine);
	if (known && strip.groups.some(({ id }) => id === known.group)) {
		return { kind: "join", group: known.group };
	}
	if (known && strip.closed.some(({ id }) => id === known.group)) {
		return { kind: "reopen", group: known.group };
	}
	return { kind: "make", machine };
}

/** Carries out a placement. A reopen joins the group, so the caller reopens
 *  the closed group first. */
export function placeOnMachine<T extends Identified>(
	strip: TabStrip<T>,
	memory: MachineMemory,
	tabId: string,
	placement: Placement,
	newGroupId: () => string,
): { strip: TabStrip<T>; memory: MachineMemory } {
	switch (placement.kind) {
		case "stay":
			return { strip, memory };
		case "leave":
			return { strip: removeFromGroup(strip, tabId), memory };
		case "join":
		case "reopen":
			return {
				strip: reveal(addToGroup(strip, tabId, placement.group), tabId),
				memory,
			};
		case "make":
			return makeGroup(strip, memory, tabId, placement.machine, newGroupId());
	}
}

function makeGroup<T extends Identified>(
	strip: TabStrip<T>,
	memory: MachineMemory,
	tabId: string,
	machine: string,
	groupId: string,
): { strip: TabStrip<T>; memory: MachineMemory } {
	const kept = memory.groups.find((entry) => entry.machine === machine);
	const others = memory.groups.filter((entry) => entry.machine !== machine);
	const color =
		kept?.color ??
		newGroupColor(removeFromGroup(strip, tabId), rememberedColors(memory));
	const made = addToNewGroup(strip, tabId, groupId, []);

	return {
		strip: recolorGroup(renameGroup(made, groupId, machine), groupId, color),
		memory: {
			...memory,
			groups: [...others, { machine, group: groupId, color }],
		},
	};
}

/** Remembers what the user's arrangement says of the machines: a repository
 *  moved out of its machine's group stays out of it, one moved back ends that,
 *  and the color given a machine's group is the color the machine keeps. */
export function noteArranged<
	T extends Identified & { readonly repoPath: string | null },
>(
	memory: MachineMemory,
	before: TabStrip<T>,
	after: TabStrip<T>,
): MachineMemory {
	let noted = memory;
	for (const { id, repoPath } of after.tabs) {
		if (repoPath === null) continue;

		noted = noteMoved(noted, before, after, id, repoPath);
	}
	for (const { id, color } of after.groups) {
		noted = noteRecolored(noted, id, color);
	}

	return noted;
}

function noteMoved<T extends Identified>(
	memory: MachineMemory,
	before: TabStrip<T>,
	after: TabStrip<T>,
	tabId: string,
	path: string,
): MachineMemory {
	const machine = machineOf(path);
	const was = groupOf(before.groups, tabId)?.id;
	const is = groupOf(after.groups, tabId)?.id;
	if (machine === null || was === is) return memory;
	if (memory.ungrouped.includes(machine)) return memory;

	const own = memory.groups.find((entry) => entry.machine === machine);
	const rest = memory.placed.filter((placed) => placed !== path);
	const placed = own !== undefined && is === own.group ? rest : [...rest, path];

	return { ...memory, placed };
}

/** Stops Trunk making a group for a machine whose group the user ungrouped. */
export function noteUngrouped(
	memory: MachineMemory,
	groupId: string,
): MachineMemory {
	const own = memory.groups.find(({ group }) => group === groupId);
	if (own === undefined || memory.ungrouped.includes(own.machine)) {
		return memory;
	}

	return { ...memory, ungrouped: [...memory.ungrouped, own.machine] };
}

function noteRecolored(
	memory: MachineMemory,
	groupId: string,
	color: LaneColor,
): MachineMemory {
	const own = memory.groups.find(({ group }) => group === groupId);
	if (own === undefined || own.color === color) return memory;

	return {
		...memory,
		groups: memory.groups.map((entry) =>
			entry === own ? { ...entry, color } : entry,
		),
	};
}

export function rememberedColors(memory: MachineMemory): LaneColor[] {
	return memory.groups.map(({ color }) => color);
}

/** Gathers the tabs of each machine's repositories that no group holds into
 *  that machine's group, made at the machine's first tab. It runs once, when
 *  no arrangement of the user's says otherwise. */
export function gatherMachines<
	T extends Identified & { readonly repoPath: string | null },
>(
	strip: TabStrip<T>,
	memory: MachineMemory,
	grouping: boolean,
	newGroupId: () => string,
): { strip: TabStrip<T>; memory: MachineMemory } {
	let gathered = { strip, memory };
	for (const { id, repoPath } of strip.tabs) {
		if (repoPath === null) continue;
		if (groupOf(gathered.strip.groups, id) !== undefined) continue;

		const placement = machinePlacement(gathered.strip, gathered.memory, id, {
			path: repoPath,
			grouping,
		});
		gathered = placeOnMachine(
			gathered.strip,
			gathered.memory,
			id,
			placement,
			newGroupId,
		);
	}

	return gathered;
}
