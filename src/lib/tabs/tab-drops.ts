import {
	groupOf,
	type Identified,
	itemBefore,
	lastMember,
	lift,
	place,
	type StripItem,
	type TabGroup,
	type TabStrip,
} from "./tab-strip.js";

/** The items a drop falls between, null past either end of the strip. A drop
 *  is never placed by an index, since the strip counts chips as well as tabs. */
interface DropGap {
	readonly previous: StripItem | null;
	readonly next: StripItem | null;
}

/** Whether a tab dropped right after a group's last tab joins the group. */
export type TrailingTabDrop = "join-group" | "outside";

export interface TabDropGap extends DropGap {
	readonly trailing: TrailingTabDrop;
}

export function dropTab<T extends Identified>(
	strip: TabStrip<T>,
	tabId: string,
	gap: TabDropGap,
): TabStrip<T> {
	const moved = strip.tabs.find(({ id }) => id === tabId);
	if (moved === undefined) return strip;

	const { previous } = gap;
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
	const placed = place(rest, [moved], tabLanding(rest, previous));

	const target = groupForTabDrop(strip.groups, gap);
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

export function dropGroup<T extends Identified>(
	strip: TabStrip<T>,
	groupId: string,
	gap: DropGap,
): TabStrip<T> {
	const group = strip.groups.find(({ id }) => id === groupId);
	if (group === undefined) return strip;

	const { previous } = gap;
	if (previous?.kind === "tab" && group.members.includes(previous.id)) {
		return strip;
	}

	const run = strip.tabs.filter(({ id }) => group.members.includes(id));
	const rest = run.reduce((lifted, { id }) => lift(lifted, id), strip);

	return place(rest, run, groupLanding(strip.groups, gap));
}

/** The group a tab dropped in the gap ends up in. */
export function groupForTabDrop(
	groups: readonly TabGroup[],
	{ previous, next, trailing }: TabDropGap,
): TabGroup | undefined {
	if (previous === null || previous.kind === "closed") return undefined;

	if (previous.kind === "chip") {
		const group = groups.find(({ id }) => id === previous.id);
		return group?.folded ? undefined : group;
	}

	const group = groupOf(groups, previous.id);
	if (group === undefined) return undefined;

	const inside = next?.kind === "tab" && group.members.includes(next.id);
	return inside || trailing === "join-group" ? group : undefined;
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

/** The item a dropped group lands right after, null for the strip's start. */
function groupLanding(
	groups: readonly TabGroup[],
	{ previous, next }: DropGap,
): string | null {
	if (previous === null) return null;

	if (previous.kind === "chip") {
		const headed = groups.find(({ id }) => id === previous.id);
		return headed === undefined ? previous.id : lastMember(headed);
	}

	const run = groupOf(groups, previous.id);
	if (run === undefined) return previous.id;

	const inside = next?.kind === "tab" && run.members.includes(next.id);
	return inside ? lastMember(run) : previous.id;
}

function inRunOrder<T extends Identified>(
	tabs: readonly T[],
	members: readonly string[],
): string[] {
	return tabs.filter(({ id }) => members.includes(id)).map(({ id }) => id);
}
