import type { LaneColor } from "../../../lib/lane-color.js";
import { closeGroup } from "../../../lib/tabs/closed-groups.js";
import { toggleFold } from "../../../lib/tabs/tab-groups.js";
import {
	type StripItem,
	stripItems,
	type TabStrip,
} from "../../../lib/tabs/tab-strip.js";

export interface Tab {
	readonly id: string;
}

export function stripOf(...ids: readonly string[]): TabStrip<Tab> {
	return { tabs: ids.map((id) => ({ id })), groups: [], closed: [] };
}

export function order(strip: TabStrip<Tab>): string[] {
	return strip.tabs.map(({ id }) => id);
}

export function places(strip: TabStrip<Tab>): string[] {
	const drawn = {
		tab: (id: string) => id,
		chip: (id: string) => `(${id})`,
		closed: (id: string) => `[${id}]`,
	};

	return stripItems(strip).map(({ kind, id }) => drawn[kind](id));
}

export function membersOf(
	strip: TabStrip<Tab>,
): Record<string, readonly string[]> {
	return Object.fromEntries(
		strip.groups.map(({ id, members }) => [id, members]),
	);
}

export function folded(strip: TabStrip<Tab>, groupId: string): TabStrip<Tab> {
	return toggleFold(strip, groupId);
}

export function grouped(
	ids: readonly string[],
	groups: Record<string, readonly string[]>,
): TabStrip<Tab> {
	return {
		tabs: ids.map((id) => ({ id })),
		groups: Object.entries(groups).map(([id, members], index) => ({
			id,
			name: id,
			color: (index % 8) as LaneColor,
			folded: false,
			members,
		})),
		closed: [],
	};
}

export const tab = (id: string): StripItem => ({ kind: "tab", id });
export const chip = (id: string): StripItem => ({ kind: "chip", id });
export const closedChip = (id: string): StripItem => ({ kind: "closed", id });

export function withClosedChips(
	ids: readonly string[],
	runs: Record<string, readonly string[]>,
): TabStrip<Tab> {
	const [first, ...rest] = ids;
	const lastRun = Object.values(runs).at(-1) ?? [];
	const withShut = [
		"lead",
		first,
		"shut",
		...rest.filter((id) => !lastRun.includes(id)),
		"lost",
		"also",
		...lastRun,
	];
	const shut = {
		lead: ["lead"],
		shut: ["shut"],
		lost: ["lost"],
		also: ["also"],
	};
	const strip = grouped(withShut, { ...runs, ...shut });

	return Object.keys(shut).reduce(
		(closed, groupId) => closeGroup(closed, groupId),
		strip,
	);
}

export function shutGroup(after: string | null, id = "shut") {
	return { id, name: id, color: 5 as const, after, tabs: [{ id: "x" }] };
}

export function slotsFor(strip: TabStrip<Tab>, moving: StripItem) {
	const items = stripItems(strip).filter(
		(item) => item.kind !== moving.kind || item.id !== moving.id,
	);
	return [null, ...items].map((previous, index) => ({
		previous,
		next: items[index] ?? null,
	}));
}
