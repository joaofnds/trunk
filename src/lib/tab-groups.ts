export type LaneColor = 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7;

export interface TabGroup {
	readonly id: string;
	readonly name: string;
	readonly color: LaneColor;
	readonly folded: boolean;
	readonly members: readonly string[];
}

interface Identified {
	readonly id: string;
}

export interface TabStrip<T extends Identified> {
	readonly tabs: readonly T[];
	readonly groups: readonly TabGroup[];
}

const LANE_COLORS: readonly LaneColor[] = [0, 1, 2, 3, 4, 5, 6, 7];

export function isLaneColor(color: unknown): color is LaneColor {
	return LANE_COLORS.some((lane) => lane === color);
}

/** The name a group shows, blank when the user gave it none or only spaces. */
export function groupName(group: TabGroup): string {
	return group.name.trim();
}

export function addToNewGroup<T extends Identified>(
	strip: TabStrip<T>,
	tabId: string,
	groupId: string,
): TabStrip<T> {
	const { tabs, groups } = withdraw(strip, tabId);
	const group: TabGroup = {
		id: groupId,
		name: "",
		color: unusedColor(groups),
		folded: false,
		members: [tabId],
	};

	return { tabs, groups: [...groups, group] };
}

export function addToGroup<T extends Identified>(
	strip: TabStrip<T>,
	tabId: string,
	groupId: string,
): TabStrip<T> {
	const { tabs, groups } = withdraw(strip, tabId);
	const group = groups.find(({ id }) => id === groupId);
	if (group === undefined) return strip;

	return {
		tabs: moveAfter(tabs, tabId, lastMember(group)),
		groups: replace(groups, { ...group, members: [...group.members, tabId] }),
	};
}

export function ungroup<T extends Identified>(
	strip: TabStrip<T>,
	groupId: string,
): TabStrip<T> {
	return {
		tabs: strip.tabs,
		groups: strip.groups.filter(({ id }) => id !== groupId),
	};
}

export function renameGroup<T extends Identified>(
	strip: TabStrip<T>,
	groupId: string,
	name: string,
): TabStrip<T> {
	return edit(strip, groupId, (group) => ({ ...group, name }));
}

export function recolorGroup<T extends Identified>(
	strip: TabStrip<T>,
	groupId: string,
	color: LaneColor,
): TabStrip<T> {
	return edit(strip, groupId, (group) => ({ ...group, color }));
}

export function toggleFold<T extends Identified>(
	strip: TabStrip<T>,
	groupId: string,
): TabStrip<T> {
	return edit(strip, groupId, (group) => ({ ...group, folded: !group.folded }));
}

export function groupOf(
	groups: readonly TabGroup[],
	tabId: string,
): TabGroup | undefined {
	return groups.find(({ members }) => members.includes(tabId));
}

function withdraw<T extends Identified>(
	strip: TabStrip<T>,
	tabId: string,
): TabStrip<T> {
	const group = groupOf(strip.groups, tabId);
	if (group === undefined) return strip;

	const members = group.members.filter((id) => id !== tabId);
	const position = group.members.indexOf(tabId);
	const inside = position > 0 && position < group.members.length - 1;
	const tabs = inside
		? moveAfter(strip.tabs, tabId, lastMember(group))
		: strip.tabs;

	if (members.length === 0) {
		return { tabs, groups: strip.groups.filter(({ id }) => id !== group.id) };
	}
	return { tabs, groups: replace(strip.groups, { ...group, members }) };
}

function edit<T extends Identified>(
	strip: TabStrip<T>,
	groupId: string,
	change: (group: TabGroup) => TabGroup,
): TabStrip<T> {
	return {
		tabs: strip.tabs,
		groups: strip.groups.map((group) =>
			group.id === groupId ? change(group) : group,
		),
	};
}

function replace(
	groups: readonly TabGroup[],
	changed: TabGroup,
): readonly TabGroup[] {
	return groups.map((group) => (group.id === changed.id ? changed : group));
}

function lastMember(group: TabGroup): string {
	return group.members[group.members.length - 1];
}

function moveAfter<T extends Identified>(
	tabs: readonly T[],
	tabId: string,
	anchorId: string,
): readonly T[] {
	const moved = tabs.find(({ id }) => id === tabId);
	if (moved === undefined) return tabs;

	const rest = tabs.filter(({ id }) => id !== tabId);
	const anchor = rest.findIndex(({ id }) => id === anchorId);
	return [...rest.slice(0, anchor + 1), moved, ...rest.slice(anchor + 1)];
}

function unusedColor(groups: readonly TabGroup[]): LaneColor {
	const used = new Set(groups.map(({ color }) => color));
	return LANE_COLORS.find((color) => !used.has(color)) ?? 0;
}

export function activeAfterFold<T extends Identified>(
	strip: TabStrip<T>,
	groupId: string,
	activeId: string,
): string | null {
	const folding = strip.groups.find(({ id }) => id === groupId);
	if (folding === undefined || !folding.members.includes(activeId)) {
		return activeId;
	}

	const hidden = new Set(
		strip.groups
			.filter((group) => group.folded || group.id === groupId)
			.flatMap(({ members }) => members),
	);
	const index = strip.tabs.findIndex(({ id }) => id === activeId);
	const right = strip.tabs.slice(index + 1);
	const left = strip.tabs.slice(0, index).reverse();
	const next = [...right, ...left].find(({ id }) => !hidden.has(id));
	return next?.id ?? null;
}

export function reveal<T extends Identified>(
	strip: TabStrip<T>,
	tabId: string,
): TabStrip<T> {
	const group = groupOf(strip.groups, tabId);
	if (group === undefined || !group.folded) return strip;

	return edit(strip, group.id, (found) => ({ ...found, folded: false }));
}

/** The tab to activate when the active tab closes, as Chromium picks it: a
 *  neighbour in its own group first, then the nearest tab no folded group
 *  hides, and only when every other tab is folded away the one that takes
 *  its place. */
export function activeAfterClose<T extends Identified>(
	strip: TabStrip<T>,
	tabId: string,
): string | null {
	const index = strip.tabs.findIndex(({ id }) => id === tabId);
	const rest = strip.tabs.filter(({ id }) => id !== tabId);
	if (index === -1 || rest.length === 0) return null;

	const own = groupOf(strip.groups, tabId);
	const right = strip.tabs.slice(index + 1);
	const left = strip.tabs.slice(0, index).reverse();
	const sibling = [right[0], left[0]].find(
		(tab) => tab !== undefined && own?.members.includes(tab.id),
	);
	if (sibling !== undefined) return sibling.id;

	const hidden = hiddenTabs(strip.groups);
	const shown = [...right, ...left].find(({ id }) => !hidden.has(id));

	return (shown ?? rest[Math.min(index, rest.length - 1)]).id;
}

/** The tab to show in place of one that closes before the user has picked any:
 *  the first tab no folded group hides, or, when every other tab is folded away,
 *  the one {@link activeAfterClose} picks. */
export function firstShownBesides<T extends Identified>(
	strip: TabStrip<T>,
	tabId: string,
): string | null {
	const hidden = hiddenTabs(strip.groups);
	const shown = strip.tabs.find(({ id }) => id !== tabId && !hidden.has(id));

	return shown?.id ?? activeAfterClose(strip, tabId);
}

function hiddenTabs(groups: readonly TabGroup[]): Set<string> {
	return new Set(
		groups.filter(({ folded }) => folded).flatMap(({ members }) => members),
	);
}

export type TabStep = -1 | 1;

export function canMoveTab<T extends Identified>(
	strip: TabStrip<T>,
	tabId: string,
	step: TabStep,
): boolean {
	const index = strip.tabs.findIndex(({ id }) => id === tabId);
	if (index === -1) return false;
	if (groupOf(strip.groups, tabId) !== undefined) return true;

	const to = index + step;
	return to >= 0 && to < strip.tabs.length;
}

export function moveTab<T extends Identified>(
	strip: TabStrip<T>,
	tabId: string,
	step: TabStep,
): TabStrip<T> {
	if (!canMoveTab(strip, tabId, step)) return strip;

	const index = strip.tabs.findIndex(({ id }) => id === tabId);
	const neighbor = strip.tabs[index + step];
	const own = groupOf(strip.groups, tabId);
	const target =
		neighbor === undefined ? undefined : groupOf(strip.groups, neighbor.id);

	if (own !== undefined && target?.id === own.id) {
		const at = own.members.indexOf(tabId);
		return {
			tabs: swapAt(strip.tabs, index, index + step),
			groups: replace(strip.groups, {
				...own,
				members: swapAt(own.members, at, at + step),
			}),
		};
	}
	if (own !== undefined) return withdraw(strip, tabId);
	if (target === undefined) {
		return {
			tabs: swapAt(strip.tabs, index, index + step),
			groups: strip.groups,
		};
	}
	if (target.folded) {
		const tabs =
			step === 1
				? moveAfter(strip.tabs, tabId, lastMember(target))
				: moveBefore(strip.tabs, tabId, target.members[0]);
		return { tabs, groups: strip.groups };
	}

	const members =
		step === 1 ? [tabId, ...target.members] : [...target.members, tabId];
	return {
		tabs: strip.tabs,
		groups: replace(strip.groups, { ...target, members }),
	};
}

function swapAt<E>(items: readonly E[], one: number, other: number): E[] {
	const swapped = [...items];
	swapped[one] = items[other];
	swapped[other] = items[one];
	return swapped;
}

function moveBefore<T extends Identified>(
	tabs: readonly T[],
	tabId: string,
	anchorId: string,
): readonly T[] {
	const moved = tabs.find(({ id }) => id === tabId);
	if (moved === undefined) return tabs;

	const rest = tabs.filter(({ id }) => id !== tabId);
	const anchor = rest.findIndex(({ id }) => id === anchorId);
	return [...rest.slice(0, anchor), moved, ...rest.slice(anchor)];
}

export function repair<T extends Identified>(strip: TabStrip<T>): TabStrip<T> {
	const owner = new Map<string, string>();
	for (const group of strip.groups) {
		for (const member of group.members) {
			if (!owner.has(member)) owner.set(member, group.id);
		}
	}

	const tabs: T[] = [];
	const gathered = new Set<string>();
	for (const tab of strip.tabs) {
		const groupId = owner.get(tab.id);
		if (groupId === undefined) {
			tabs.push(tab);
		} else if (!gathered.has(groupId)) {
			gathered.add(groupId);
			tabs.push(...strip.tabs.filter(({ id }) => owner.get(id) === groupId));
		}
	}

	const groups = strip.groups
		.map((group) => ({
			...group,
			members: tabs
				.filter(({ id }) => owner.get(id) === group.id)
				.map(({ id }) => id),
		}))
		.filter(({ members }) => members.length > 0);
	return { tabs, groups };
}

export interface StripItem {
	readonly kind: "tab" | "chip";
	readonly id: string;
}

export function stripItems<T extends Identified>(
	strip: TabStrip<T>,
): StripItem[] {
	const items: StripItem[] = [];
	for (const { id } of strip.tabs) {
		const group = groupOf(strip.groups, id);
		if (group === undefined) {
			items.push({ kind: "tab", id });
			continue;
		}

		if (group.members[0] === id) items.push({ kind: "chip", id: group.id });
		if (!group.folded) items.push({ kind: "tab", id });
	}
	return items;
}

/** Places a dragged tab by the items it was dropped between, never by an
 *  index, since the strip's elements count chips as well as tabs. */
export function dropTab<T extends Identified>(
	strip: TabStrip<T>,
	tabId: string,
	previous: StripItem | null,
	next: StripItem | null,
): TabStrip<T> {
	const moved = strip.tabs.find(({ id }) => id === tabId);
	if (moved === undefined) return strip;

	const own = groupOf(strip.groups, tabId);
	const alone = own?.members.length === 1;
	if (alone && previous?.kind === "chip" && previous.id === own.id) {
		return strip;
	}

	const rest = strip.tabs.filter(({ id }) => id !== tabId);
	const groups = strip.groups.map((group) => ({
		...group,
		members: group.members.filter((id) => id !== tabId),
	}));
	const target = previous && landingGroup(groups, previous, next, own?.id);
	const at = tabLanding(rest, groups, previous);
	const tabs = [...rest.slice(0, at), moved, ...rest.slice(at)];

	const regrouped = groups
		.map((group) =>
			group.id === target?.id
				? { ...group, members: inRunOrder(tabs, [...group.members, tabId]) }
				: group,
		)
		.filter(({ members }) => members.length > 0);
	return { tabs, groups: regrouped };
}

function landingGroup(
	groups: readonly TabGroup[],
	previous: StripItem,
	next: StripItem | null,
	ownId: string | undefined,
): TabGroup | undefined {
	if (previous.kind === "chip") {
		const group = groups.find(({ id }) => id === previous.id);
		return group?.folded ? undefined : group;
	}

	const group = groupOf(groups, previous.id);
	if (group === undefined) return undefined;

	const inside = next?.kind === "tab" && group.members.includes(next.id);
	return inside || group.id === ownId ? group : undefined;
}

function tabLanding<T extends Identified>(
	rest: readonly T[],
	groups: readonly TabGroup[],
	previous: StripItem | null,
): number {
	if (previous === null) return 0;
	if (previous.kind === "tab") return indexOf(rest, previous.id) + 1;

	const group = groups.find(({ id }) => id === previous.id);
	if (group === undefined || group.members.length === 0) return 0;
	if (group.folded) return indexOf(rest, lastMember(group)) + 1;
	return indexOf(rest, group.members[0]);
}

export function dropGroup<T extends Identified>(
	strip: TabStrip<T>,
	groupId: string,
	previous: StripItem | null,
	next: StripItem | null,
): TabStrip<T> {
	const group = strip.groups.find(({ id }) => id === groupId);
	if (group === undefined) return strip;
	if (previous?.kind === "tab" && group.members.includes(previous.id)) {
		return strip;
	}

	const block = strip.tabs.filter(({ id }) => group.members.includes(id));
	const rest = strip.tabs.filter(({ id }) => !group.members.includes(id));
	const at = groupLanding(rest, strip.groups, previous, next);
	return {
		tabs: [...rest.slice(0, at), ...block, ...rest.slice(at)],
		groups: strip.groups,
	};
}

function groupLanding<T extends Identified>(
	rest: readonly T[],
	groups: readonly TabGroup[],
	previous: StripItem | null,
	next: StripItem | null,
): number {
	if (previous === null) return 0;

	const other =
		previous.kind === "chip"
			? groups.find(({ id }) => id === previous.id)
			: groupOf(groups, previous.id);
	const inside =
		other !== undefined &&
		(previous.kind === "chip" ||
			(next?.kind === "tab" && other.members.includes(next.id)));
	const anchor = inside ? lastMember(other) : previous.id;
	return indexOf(rest, anchor) + 1;
}

function inRunOrder<T extends Identified>(
	tabs: readonly T[],
	members: readonly string[],
): string[] {
	return tabs.filter(({ id }) => members.includes(id)).map(({ id }) => id);
}

function indexOf<T extends Identified>(
	tabs: readonly T[],
	tabId: string,
): number {
	return tabs.findIndex(({ id }) => id === tabId);
}
