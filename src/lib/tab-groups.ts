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

const LANE_COLORS: readonly LaneColor[] = [0, 1, 2, 3, 4, 5, 6, 7];

export function isLaneColor(color: unknown): color is LaneColor {
	return LANE_COLORS.some((lane) => lane === color);
}

/** The name a group shows, blank when the user gave it none or only spaces. */
export function groupName(group: { readonly name: string }): string {
	return group.name.trim();
}

/** Gathers a tab into a new group, in the first color no group, closed group
 *  or `remembered` color holds. */
export function addToNewGroup<T extends Identified>(
	strip: TabStrip<T>,
	tabId: string,
	groupId: string,
	remembered: readonly LaneColor[],
): TabStrip<T> {
	const withdrawn = removeFromGroup(strip, tabId);
	const group: TabGroup = {
		id: groupId,
		name: "",
		color: newGroupColor(withdrawn, remembered),
		folded: false,
		members: [tabId],
	};

	return { ...withdrawn, groups: [...withdrawn.groups, group] };
}

export function addToGroup<T extends Identified>(
	strip: TabStrip<T>,
	tabId: string,
	groupId: string,
): TabStrip<T> {
	const withdrawn = removeFromGroup(strip, tabId);
	const group = withdrawn.groups.find(({ id }) => id === groupId);
	if (group === undefined) return strip;

	return {
		...moveAfter(withdrawn, tabId, lastMember(group)),
		groups: replace(withdrawn.groups, {
			...group,
			members: [...group.members, tabId],
		}),
	};
}

export function ungroup<T extends Identified>(
	strip: TabStrip<T>,
	groupId: string,
): TabStrip<T> {
	return {
		...strip,
		groups: strip.groups.filter(({ id }) => id !== groupId),
	};
}

/** Closes a group's tabs and keeps the group where its chip stood, to open
 *  them again. */
export function closeGroup<T extends Identified>(
	strip: TabStrip<T>,
	groupId: string,
): TabStrip<T> {
	const group = strip.groups.find(({ id }) => id === groupId);
	if (group === undefined) return strip;

	const members = strip.tabs.filter(({ id }) => group.members.includes(id));
	const after = itemBefore(strip, group.members[0]);
	const lifted = members.reduce((rest, { id }) => lift(rest, id), strip);
	const closed: ClosedGroup<T> = {
		id: group.id,
		name: group.name,
		color: group.color,
		after,
		tabs: members,
	};

	return {
		...placeClosed(lifted, closed),
		groups: lifted.groups.filter(({ id }) => id !== groupId),
	};
}

/** Closes one tab. A group it was the last tab of goes with it. */
export function removeTab<T extends Identified>(
	strip: TabStrip<T>,
	tabId: string,
): TabStrip<T> {
	const lifted = lift(strip, tabId);
	const groups = strip.groups
		.map((group) => ({
			...group,
			members: group.members.filter((id) => id !== tabId),
		}))
		.filter(({ members }) => members.length > 0);

	return { ...lifted, groups };
}

/** Closes many tabs at once. A group they empty is kept as a closed group,
 *  since the user closed its tabs and not the group. */
export function closeTabs<T extends Identified>(
	strip: TabStrip<T>,
	tabIds: readonly string[],
): TabStrip<T> {
	const emptied = strip.groups.filter(({ members }) =>
		members.every((id) => tabIds.includes(id)),
	);
	const closed = emptied.reduce(
		(rest, group) => closeGroup(rest, group.id),
		strip,
	);

	return tabIds.reduce((rest, tabId) => removeTab(rest, tabId), closed);
}

/** Opens a closed group's tabs again where its chip stood. A tab already
 *  open elsewhere in the strip moves into the group. */
export function reopenGroup<T extends Identified>(
	strip: TabStrip<T>,
	groupId: string,
	tabs: readonly T[],
): TabStrip<T> {
	const moved = tabs.filter(({ id }) => indexOf(strip.tabs, id) !== -1);
	const rest = moved.reduce((left, { id }) => removeTab(left, id), strip);
	const closed = rest.closed.find(({ id }) => id === groupId);
	if (closed === undefined) return strip;

	let placed = forgetGroup(rest, groupId);
	let after = closed.after;
	for (const tab of tabs) {
		placed = place(placed, tab, after);
		after = tab.id;
	}
	const group: TabGroup = {
		id: closed.id,
		name: closed.name,
		color: closed.color,
		folded: false,
		members: tabs.map(({ id }) => id),
	};

	return { ...placed, groups: [...placed.groups, group] };
}

/** Closes a tab whose repository could not be opened. It leaves its group,
 *  except that the group's last such tab closes the group, which keeps every
 *  tab of it that failed, so a group none of whose repositories opens stays
 *  whole. */
export function closeFailed<T extends Identified>(
	strip: TabStrip<T>,
	tabId: string,
	failed: readonly T[],
): TabStrip<T> {
	const group = groupOf(strip.groups, tabId);
	if (group === undefined || group.members.length > 1) {
		return removeTab(strip, tabId);
	}

	const closed = closeGroup(strip, group.id);
	return {
		...closed,
		closed: closed.closed.map((kept) =>
			kept.id === group.id ? { ...kept, tabs: failed } : kept,
		),
	};
}

/** Removes a closed group for good. The chips after it keep their place. */
export function forgetGroup<T extends Identified>(
	strip: TabStrip<T>,
	groupId: string,
): TabStrip<T> {
	const forgotten = strip.closed.find(({ id }) => id === groupId);
	if (forgotten === undefined) return strip;

	return {
		...strip,
		closed: strip.closed
			.filter(({ id }) => id !== groupId)
			.map((group) =>
				group.after === groupId ? { ...group, after: forgotten.after } : group,
			),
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

/** Takes a tab out of its group, to just after the group's run when it stood
 *  inside it. */
export function removeFromGroup<T extends Identified>(
	strip: TabStrip<T>,
	tabId: string,
): TabStrip<T> {
	const group = groupOf(strip.groups, tabId);
	if (group === undefined) return strip;

	const members = group.members.filter((id) => id !== tabId);
	const position = group.members.indexOf(tabId);
	const inside = position > 0 && position < group.members.length - 1;
	const moved = inside ? moveAfter(strip, tabId, lastMember(group)) : strip;

	if (members.length === 0) {
		return {
			...moved,
			groups: strip.groups.filter(({ id }) => id !== group.id),
		};
	}
	return { ...moved, groups: replace(strip.groups, { ...group, members }) };
}

function edit<T extends Identified>(
	strip: TabStrip<T>,
	groupId: string,
	change: (group: TabGroup) => TabGroup,
): TabStrip<T> {
	return {
		...strip,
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
	strip: TabStrip<T>,
	tabId: string,
	anchorId: string,
): TabStrip<T> {
	const moved = strip.tabs.find(({ id }) => id === tabId);
	if (moved === undefined) return strip;

	return place(lift(strip, tabId), moved, anchorId);
}

function moveBefore<T extends Identified>(
	strip: TabStrip<T>,
	tabId: string,
	anchorId: string,
): TabStrip<T> {
	const moved = strip.tabs.find(({ id }) => id === tabId);
	if (moved === undefined) return strip;

	const lifted = lift(strip, tabId);
	return place(lifted, moved, itemBefore(lifted, anchorId));
}

/** Takes a tab out of the strip. A closed chip that followed it stays where it
 *  stood, after whatever stood before the tab. */
function lift<T extends Identified>(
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

/** Puts a tab right after a tab or a closed chip, or at the strip's start for
 *  null. A closed chip that followed that place now follows the tab. */
function place<T extends Identified>(
	strip: TabStrip<T>,
	tab: T,
	after: string | null,
): TabStrip<T> {
	const at = indexOf(strip.tabs, tabBehind(strip.closed, after) ?? "") + 1;

	return {
		tabs: [...strip.tabs.slice(0, at), tab, ...strip.tabs.slice(at)],
		groups: strip.groups,
		closed: strip.closed.map((group) =>
			group.after === after ? { ...group, after: tab.id } : group,
		),
	};
}

/** Puts a closed chip right after the item it names. A closed chip that
 *  followed that item now follows it. */
function placeClosed<T extends Identified>(
	strip: TabStrip<T>,
	placed: ClosedGroup<T>,
): TabStrip<T> {
	return {
		...strip,
		closed: [
			...strip.closed.map((group) =>
				group.after === placed.after ? { ...group, after: placed.id } : group,
			),
			placed,
		],
	};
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

/** The tab or closed chip right before a tab, null at the strip's start. */
function itemBefore<T extends Identified>(
	strip: TabStrip<T>,
	tabId: string,
): string | null {
	const index = indexOf(strip.tabs, tabId);
	const previous = index > 0 ? strip.tabs[index - 1].id : null;

	return closedAfter(strip.closed, previous).at(-1)?.id ?? previous;
}

/** The first color no group, closed group or `remembered` color holds, or
 *  the first color again when all eight are taken. */
export function newGroupColor<T extends Identified>(
	strip: TabStrip<T>,
	remembered: readonly LaneColor[],
): LaneColor {
	const used = new Set([
		...strip.groups.map(({ color }) => color),
		...strip.closed.map(({ color }) => color),
		...remembered,
	]);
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
	const index = indexOf(strip.tabs, activeId);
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
	const index = indexOf(strip.tabs, tabId);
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
	const index = indexOf(strip.tabs, tabId);
	if (index === -1) return false;
	if (groupOf(strip.groups, tabId) !== undefined) return true;
	if (closedBeside(strip, tabId, step) !== undefined) return true;

	const to = index + step;
	return to >= 0 && to < strip.tabs.length;
}

/** The closed chip right beside a tab on the side it steps to. */
function closedBeside<T extends Identified>(
	strip: TabStrip<T>,
	tabId: string,
	step: TabStep,
): ClosedGroup<T> | undefined {
	if (step === 1) return strip.closed.find(({ after }) => after === tabId);

	const before = itemBefore(strip, tabId);
	return strip.closed.find(({ id }) => id === before);
}

export function moveTab<T extends Identified>(
	strip: TabStrip<T>,
	tabId: string,
	step: TabStep,
): TabStrip<T> {
	if (!canMoveTab(strip, tabId, step)) return strip;

	const index = indexOf(strip.tabs, tabId);
	const neighbor = strip.tabs[index + step];
	const own = groupOf(strip.groups, tabId);
	const hop = own === undefined ? closedBeside(strip, tabId, step) : undefined;
	if (hop !== undefined) {
		const moved = strip.tabs[index];
		const lifted = lift(strip, tabId);
		return place(lifted, moved, step === 1 ? hop.id : hop.after);
	}

	const target =
		neighbor === undefined ? undefined : groupOf(strip.groups, neighbor.id);

	if (own !== undefined && target?.id === own.id) {
		const at = own.members.indexOf(tabId);
		return {
			...stepPast(strip, tabId, neighbor.id, step),
			groups: replace(strip.groups, {
				...own,
				members: swapAt(own.members, at, at + step),
			}),
		};
	}
	if (own !== undefined) return removeFromGroup(strip, tabId);
	if (target === undefined) return stepPast(strip, tabId, neighbor.id, step);
	if (target.folded) {
		return step === 1
			? moveAfter(strip, tabId, lastMember(target))
			: moveBefore(strip, tabId, target.members[0]);
	}

	const members =
		step === 1 ? [tabId, ...target.members] : [...target.members, tabId];
	return { ...strip, groups: replace(strip.groups, { ...target, members }) };
}

function swapAt<E>(items: readonly E[], one: number, other: number): E[] {
	const swapped = [...items];
	swapped[one] = items[other];
	swapped[other] = items[one];
	return swapped;
}

function stepPast<T extends Identified>(
	strip: TabStrip<T>,
	tabId: string,
	neighborId: string,
	step: TabStep,
): TabStrip<T> {
	return step === 1
		? moveAfter(strip, tabId, neighborId)
		: moveBefore(strip, tabId, neighborId);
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

	return { tabs, groups, closed: settleClosed(tabs, groups, strip.closed) };
}

/** Gives each closed group with tabs a place: after a run's last tab rather
 *  than inside the run, one after another where several follow one item, and
 *  at the strip's end where the item it followed is gone. */
function settleClosed<T extends Identified>(
	tabs: readonly T[],
	groups: readonly TabGroup[],
	closed: readonly ClosedGroup<T>[],
): readonly ClosedGroup<T>[] {
	const kept = closed.filter((group) => group.tabs.length > 0);
	const pending = kept.map((group) => ({
		id: group.id,
		after: runEnd(groups, group.after),
	}));
	const settled = new Map<string, string | null>();
	const chain = (item: string | null): string | null => {
		let last = item;
		for (const next of pending.filter(({ after }) => after === item)) {
			if (settled.has(next.id)) continue;

			settled.set(next.id, last);
			last = chain(next.id);
		}
		return last;
	};

	let end = chain(null);
	for (const { id } of tabs) end = chain(id);
	for (const { id } of pending) {
		if (settled.has(id)) continue;

		settled.set(id, end);
		end = chain(id);
	}

	return kept.map((group) => {
		const after = settled.get(group.id) ?? null;
		return after === group.after ? group : { ...group, after };
	});
}

/** The tab a closed chip saved after an item follows: the item itself, or the
 *  last tab of the run it sits inside. */
function runEnd(
	groups: readonly TabGroup[],
	item: string | null,
): string | null {
	const group = item === null ? undefined : groupOf(groups, item);
	return group === undefined ? item : lastMember(group);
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

export type TrailingTabDrop = "keep-member" | "join-group" | "outside";

/** Places a dragged tab by the items it was dropped between, never by an
 *  index, since the strip's elements count chips as well as tabs. */
export function dropTab<T extends Identified>(
	strip: TabStrip<T>,
	tabId: string,
	previous: StripItem | null,
	next: StripItem | null,
	trailing: TrailingTabDrop = "keep-member",
): TabStrip<T> {
	const moved = strip.tabs.find(({ id }) => id === tabId);
	if (moved === undefined) return strip;

	const own = groupOf(strip.groups, tabId);
	const alone = own?.members.length === 1;
	if (alone && previous?.kind === "chip" && previous.id === own.id) {
		return strip;
	}

	const groups = strip.groups.map((group) => ({
		...group,
		members: group.members.filter((id) => id !== tabId),
	}));
	const rest = { ...lift(strip, tabId), groups };
	const target = groupForTabDrop(
		strip.groups,
		tabId,
		{ previous, next },
		trailing,
	);
	const placed = place(rest, moved, tabLanding(rest, previous));

	const regrouped = groups
		.map((group) =>
			group.id === target?.id
				? {
						...group,
						members: inRunOrder(placed.tabs, [...group.members, tabId]),
					}
				: group,
		)
		.filter(({ members }) => members.length > 0);

	return { ...placed, groups: regrouped };
}

export function groupForTabDrop(
	groups: readonly TabGroup[],
	tabId: string,
	{ previous, next }: { previous: StripItem | null; next: StripItem | null },
	trailing: TrailingTabDrop,
): TabGroup | undefined {
	if (previous === null || previous.kind === "closed") return undefined;

	if (previous.kind === "chip") {
		const group = groups.find(({ id }) => id === previous.id);
		return group?.folded ? undefined : group;
	}

	const group = groupOf(groups, previous.id);
	if (group === undefined) return undefined;

	const inside = next?.kind === "tab" && group.members.includes(next.id);
	const joinsAtEnd =
		trailing === "join-group" ||
		(trailing === "keep-member" && group.members.includes(tabId));
	return inside || joinsAtEnd ? group : undefined;
}

/** The item a dropped tab lands right after, null for the strip's start. */
function tabLanding<T extends Identified>(
	rest: TabStrip<T>,
	previous: StripItem | null,
): string | null {
	if (previous === null) return null;
	if (previous.kind !== "chip") return previous.id;

	const group = rest.groups.find(({ id }) => id === previous.id);
	if (group === undefined || group.members.length === 0) return null;
	if (group.folded) return lastMember(group);
	return itemBefore(rest, group.members[0]);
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
	const rest = block.reduce((lifted, { id }) => lift(lifted, id), strip);
	let after = groupLanding(strip.groups, previous, next);
	let placed = rest;
	for (const tab of block) {
		placed = place(placed, tab, after);
		after = tab.id;
	}

	return placed;
}

/** The item a dropped group lands right after, null for the strip's start. */
function groupLanding(
	groups: readonly TabGroup[],
	previous: StripItem | null,
	next: StripItem | null,
): string | null {
	if (previous === null) return null;

	const other =
		previous.kind === "chip"
			? groups.find(({ id }) => id === previous.id)
			: groupOf(groups, previous.id);
	const inside =
		other !== undefined &&
		(previous.kind === "chip" ||
			(next?.kind === "tab" && other.members.includes(next.id)));

	return inside ? lastMember(other) : previous.id;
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
