import {
	type ClosedGroup,
	groupOf,
	type Identified,
	lastMember,
	type TabGroup,
	type TabStrip,
} from "./tab-strip.js";

/** The strip with each group's tabs side by side, each tab in one group, and
 *  no group or closed chip left without its tabs or its place. */
export function repair<T extends Identified>(strip: TabStrip<T>): TabStrip<T> {
	const owners = ownersOf(strip.groups);
	const tabs = gatherRuns(strip.tabs, owners);
	const groups = strip.groups
		.map((group) => ({
			...group,
			members: tabs
				.filter(({ id }) => owners.get(id) === group.id)
				.map(({ id }) => id),
		}))
		.filter(({ members }) => members.length > 0);

	return { tabs, groups, closed: settleClosed(tabs, groups, strip.closed) };
}

/** The group each tab belongs to, the first that lists it. */
function ownersOf(groups: readonly TabGroup[]): ReadonlyMap<string, string> {
	const owners = new Map<string, string>();
	for (const group of groups) {
		for (const member of group.members) {
			if (!owners.has(member)) owners.set(member, group.id);
		}
	}

	return owners;
}

/** The tabs with each group's together, where the first of them stands. */
function gatherRuns<T extends Identified>(
	tabs: readonly T[],
	owners: ReadonlyMap<string, string>,
): readonly T[] {
	const gathered = new Set<string>();

	return tabs.flatMap((tab) => {
		const owner = owners.get(tab.id);
		if (owner === undefined) return [tab];
		if (gathered.has(owner)) return [];

		gathered.add(owner);
		return tabs.filter(({ id }) => owners.get(id) === owner);
	});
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
