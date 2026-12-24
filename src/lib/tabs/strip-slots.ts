import type { TabLabel } from "./strip-labels.js";
import {
	type ClosedGroup,
	groupOf,
	stripItems,
	type TabGroup,
	type TabStrip,
} from "./tab-strip.js";
import type { TabInfo } from "./tab-types.js";

interface Place {
	readonly id: string;
	/** Tells the slot from every other in the strip, where a tab and a group
	 *  may share an id. A tab's is its id. */
	readonly key: string;
}

interface TabSlot extends Place {
	readonly kind: "tab";
	readonly tab: TabInfo;
	readonly label: TabLabel;
	readonly group: TabGroup | undefined;
}

/** The chip at the head of a group. */
interface ChipSlot extends Place {
	readonly kind: "chip";
	readonly group: TabGroup;
}

/** The chip a closed group leaves to reopen it by. */
interface ClosedSlot extends Place {
	readonly kind: "closed";
	readonly closed: ClosedGroup<TabInfo>;
	readonly group: undefined;
}

/** A slot the user can drag. */
export type MovableSlot = TabSlot | ChipSlot;

/** One place in the strip. */
export type Slot = MovableSlot | ClosedSlot;

/** The key of a group's chip, open or closed. */
export function chipKey(groupId: string): string {
	return `chip:${groupId}`;
}

/** The strip's places in the order they are drawn. */
export function stripSlots(
	strip: TabStrip<TabInfo>,
	activeTabId: string,
	labels: ReadonlyMap<string, TabLabel>,
): Slot[] {
	const tabs = byId(strip.tabs);
	const groups = byId(strip.groups);
	const closed = byId(strip.closed);

	const slots: Slot[] = [];
	for (const { kind, id } of stripItems(strip, activeTabId)) {
		const tab = tabs.get(id);
		const label = labels.get(id);
		const group = groups.get(id);
		const shut = closed.get(id);
		if (kind === "tab" && tab && label) {
			slots.push({
				kind,
				id,
				key: id,
				tab,
				label,
				group: groupOf(strip.groups, id),
			});
		} else if (kind === "chip" && group) {
			slots.push({ kind, id, key: chipKey(id), group });
		} else if (kind === "closed" && shut) {
			slots.push({
				kind,
				id,
				key: chipKey(id),
				closed: shut,
				group: undefined,
			});
		}
	}

	return slots;
}

/** Changes whenever the slots may stand elsewhere than they did. */
export function slotLayout(slots: readonly Slot[]): string {
	return JSON.stringify(slots.map((slot) => [slot.key, ...sizing(slot)]));
}

/** What a slot's width follows from. */
function sizing(slot: Slot) {
	switch (slot.kind) {
		case "tab":
			return [slot.tab.repoName, slot.tab.repoPath];
		case "chip":
			return [slot.group.name, slot.group.folded, slot.group.members.length];
		case "closed":
			return [slot.closed.name, slot.closed.tabs.length];
	}
}

function byId<T extends { readonly id: string }>(
	items: readonly T[],
): ReadonlyMap<string, T> {
	return new Map(items.map((item) => [item.id, item]));
}
