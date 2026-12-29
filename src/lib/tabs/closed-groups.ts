import { removeTab } from "./tab-groups.js";
import {
	type ClosedGroup,
	firstMember,
	groupOf,
	type Identified,
	indexOf,
	itemBefore,
	lift,
	place,
	type TabGroup,
	type TabStrip,
} from "./tab-strip.js";

export function closeGroup<T extends Identified>(
	strip: TabStrip<T>,
	groupId: string,
): TabStrip<T> {
	const group = strip.groups.find(({ id }) => id === groupId);
	if (group === undefined) return strip;

	const members = strip.tabs.filter(({ id }) => group.members.includes(id));
	const after = itemBefore(strip, firstMember(group));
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

export function reopenGroup<T extends Identified>(
	strip: TabStrip<T>,
	groupId: string,
	tabs: readonly T[],
): TabStrip<T> {
	const moved = tabs.filter(({ id }) => indexOf(strip.tabs, id) !== -1);
	const rest = moved.reduce((left, { id }) => removeTab(left, id), strip);
	const closed = rest.closed.find(({ id }) => id === groupId);
	if (closed === undefined) return strip;

	const placed = place(forgetGroup(rest, groupId), tabs, closed.after);
	const group: TabGroup = {
		id: closed.id,
		name: closed.name,
		color: closed.color,
		folded: false,
		members: tabs.map(({ id }) => id),
	};

	return { ...placed, groups: [...placed.groups, group] };
}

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
