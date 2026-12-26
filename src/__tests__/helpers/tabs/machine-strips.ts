import type { LaneColor } from "../../../lib/lane-color.js";
import {
	type MachineMemory,
	NO_MACHINES,
} from "../../../lib/tabs/machine-groups.js";
import type { TabGroup, TabStrip } from "../../../lib/tabs/tab-strip.js";

interface Tab {
	readonly id: string;
	readonly repoPath: string | null;
}

export const repositoryOn = (machine: string, repository: string) =>
	`tailnet://${machine}/home/me/${repository}`;

export function stripOver(tabs: Record<string, string | null>): TabStrip<Tab> {
	return {
		tabs: Object.entries(tabs).map(([id, repoPath]) => ({ id, repoPath })),
		groups: [],
		closed: [],
	};
}

export function groupOf(
	id: string,
	members: readonly string[],
	color: LaneColor = 0,
): TabGroup {
	return { id, name: id, color, folded: false, members };
}

export function withGroups(
	strip: TabStrip<Tab>,
	...groups: readonly TabGroup[]
): TabStrip<Tab> {
	return { ...strip, groups };
}

export function remembering(
	machines: Record<string, { group: string; color: LaneColor }>,
	more: Partial<MachineMemory> = {},
): MachineMemory {
	return {
		...NO_MACHINES,
		groups: Object.entries(machines).map(([machine, { group, color }]) => ({
			machine,
			group,
			color,
		})),
		...more,
	};
}

export const tabOrder = (strip: TabStrip<Tab>) =>
	strip.tabs.map(({ id }) => id);

export const countedIds = () => {
	let next = 0;
	return () => `g${++next}`;
};
