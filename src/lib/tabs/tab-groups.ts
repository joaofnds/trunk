import { LANE_COLORS, type LaneColor } from "../lane-color.js";
import {
	groupOf,
	type Identified,
	lastMember,
	lift,
	moveAfter,
	replaceGroup,
	type TabGroup,
	type TabStrip,
} from "./tab-strip.js";

/** Gathers a tab into a new group, in the first color no group, closed group
 *  or `remembered` color holds. */
export function addToNewGroup<T extends Identified>(
	strip: TabStrip<T>,
	{ tabId, groupId }: { readonly tabId: string; readonly groupId: string },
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
	{ tabId, groupId }: { readonly tabId: string; readonly groupId: string },
): TabStrip<T> {
	const withdrawn = removeFromGroup(strip, tabId);
	const group = withdrawn.groups.find(({ id }) => id === groupId);
	if (group === undefined) return strip;

	return {
		...moveAfter(withdrawn, tabId, { after: lastMember(group) }),
		groups: replaceGroup(withdrawn.groups, {
			...group,
			members: [...group.members, tabId],
		}),
	};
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
	const moved = inside
		? moveAfter(strip, tabId, { after: lastMember(group) })
		: strip;

	if (members.length === 0) {
		return {
			...moved,
			groups: strip.groups.filter(({ id }) => id !== group.id),
		};
	}
	return {
		...moved,
		groups: replaceGroup(strip.groups, { ...group, members }),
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

export function ungroup<T extends Identified>(
	strip: TabStrip<T>,
	groupId: string,
): TabStrip<T> {
	return {
		...strip,
		groups: strip.groups.filter(({ id }) => id !== groupId),
	};
}

export function renameGroup<T extends Identified>(
	strip: TabStrip<T>,
	{ groupId, name }: { readonly groupId: string; readonly name: string },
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

export function reveal<T extends Identified>(
	strip: TabStrip<T>,
	tabId: string,
): TabStrip<T> {
	const group = groupOf(strip.groups, tabId);
	if (group === undefined || !group.folded) return strip;

	return edit(strip, group.id, (found) => ({ ...found, folded: false }));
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
