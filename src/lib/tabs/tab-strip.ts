import type { LaneColor } from "../lane-color.js";

export interface TabGroup {
	readonly id: string;
	readonly name: string;
	readonly color: LaneColor;
	readonly folded: boolean;
	readonly members: readonly string[];
}

export interface Identified {
	readonly id: string;
}

/** A group whose tabs were closed together, kept in the strip as a chip that
 *  opens them again. */
export interface ClosedGroup<T extends Identified> {
	readonly id: string;
	readonly name: string;
	readonly color: LaneColor;
	/** The tab or closed group its chip follows, null at the strip's start. */
	readonly after: string | null;
	readonly tabs: readonly T[];
}

export interface TabStrip<T extends Identified> {
	readonly tabs: readonly T[];
	readonly groups: readonly TabGroup[];
	readonly closed: readonly ClosedGroup<T>[];
}

/** A place in the strip: a tab, the chip heading an open group, or the chip
 *  of a closed one. */
export interface StripItem {
	readonly kind: "tab" | "chip" | "closed";
	readonly id: string;
}

export function stripItems<T extends Identified>(
	strip: TabStrip<T>,
	activeId?: string,
): StripItem[] {
	const items: StripItem[] = closedAfter(strip.closed, null);
	for (const { id } of strip.tabs) {
		const group = groupOf(strip.groups, id);
		if (group?.members[0] === id) items.push({ kind: "chip", id: group.id });
		if (!group?.folded || id === activeId) items.push({ kind: "tab", id });
		items.push(...closedAfter(strip.closed, id));
	}

	return items;
}

export function groupOf(
	groups: readonly TabGroup[],
	tabId: string,
): TabGroup | undefined {
	return groups.find(({ members }) => members.includes(tabId));
}

/** The name a group shows, blank when the user gave it none or only spaces. */
export function groupName(group: { readonly name: string }): string {
	return group.name.trim();
}

export function indexOf<T extends Identified>(
	tabs: readonly T[],
	tabId: string,
): number {
	return tabs.findIndex(({ id }) => id === tabId);
}

export function lastMember(group: TabGroup): string {
	return group.members[group.members.length - 1];
}

export function replaceGroup(
	groups: readonly TabGroup[],
	changed: TabGroup,
): readonly TabGroup[] {
	return groups.map((group) => (group.id === changed.id ? changed : group));
}

/** The tab or closed chip right before a tab, null at the strip's start. */
export function itemBefore<T extends Identified>(
	strip: TabStrip<T>,
	tabId: string,
): string | null {
	const index = indexOf(strip.tabs, tabId);
	const previous = index > 0 ? strip.tabs[index - 1].id : null;

	return closedAfter(strip.closed, previous).at(-1)?.id ?? previous;
}

/** Takes a tab out of the strip. A closed chip that followed it stays where it
 *  stood, after whatever stood before the tab. */
export function lift<T extends Identified>(
	strip: TabStrip<T>,
	tabId: string,
): TabStrip<T> {
	const before = itemBefore(strip, tabId);

	return {
		tabs: strip.tabs.filter(({ id }) => id !== tabId),
		groups: strip.groups,
		closed: strip.closed.map((group) =>
			group.after === tabId ? { ...group, after: before } : group,
		),
	};
}

/** Puts tabs in a row right after a tab or a closed chip, or at the strip's
 *  start for null. A closed chip that followed that place now follows them. */
export function place<T extends Identified>(
	strip: TabStrip<T>,
	placed: readonly T[],
	after: string | null,
): TabStrip<T> {
	const last = placed.at(-1);
	if (last === undefined) return strip;

	const at = indexOf(strip.tabs, tabBehind(strip.closed, after) ?? "") + 1;

	return {
		tabs: [...strip.tabs.slice(0, at), ...placed, ...strip.tabs.slice(at)],
		groups: strip.groups,
		closed: strip.closed.map((group) =>
			group.after === after ? { ...group, after: last.id } : group,
		),
	};
}

export function moveAfter<T extends Identified>(
	strip: TabStrip<T>,
	tabId: string,
	{ after }: { readonly after: string | null },
): TabStrip<T> {
	const moved = strip.tabs.find(({ id }) => id === tabId);
	if (moved === undefined) return strip;

	return place(lift(strip, tabId), [moved], after);
}

export function moveBefore<T extends Identified>(
	strip: TabStrip<T>,
	tabId: string,
	{ before }: { readonly before: string },
): TabStrip<T> {
	const moved = strip.tabs.find(({ id }) => id === tabId);
	if (moved === undefined) return strip;

	const lifted = lift(strip, tabId);
	return place(lifted, [moved], itemBefore(lifted, before));
}

/** Puts a group's tabs, still in a row, right after an item outside the group,
 *  or at the strip's start for null. */
export function moveGroupAfter<T extends Identified>(
	strip: TabStrip<T>,
	group: TabGroup,
	after: string | null,
): TabStrip<T> {
	const run = strip.tabs.filter(({ id }) => group.members.includes(id));
	const rest = run.reduce((lifted, { id }) => lift(lifted, id), strip);

	return place(rest, run, after);
}

/** The closed chips that follow an item, one after another. */
function closedAfter<T extends Identified>(
	closed: readonly ClosedGroup<T>[],
	itemId: string | null,
): StripItem[] {
	const items: StripItem[] = [];
	let current = itemId;
	for (;;) {
		const next = closed.find(({ after }) => after === current);
		if (next === undefined) return items;

		items.push({ kind: "closed", id: next.id });
		current = next.id;
	}
}

/** The tab a strip item stands behind: the item itself for a tab, and for a
 *  closed chip the tab its chain of closed chips follows, or null for none. */
function tabBehind<T extends Identified>(
	closed: readonly ClosedGroup<T>[],
	itemId: string | null,
): string | null {
	let current = itemId;
	for (;;) {
		const group = closed.find(({ id }) => id === current);
		if (group === undefined) return current;
		current = group.after;
	}
}
