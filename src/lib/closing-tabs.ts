import { closeGroup, closeTabs } from "./closed-groups.js";
import { removeTab } from "./tab-groups.js";
import type { TabGroup, TabStrip } from "./tab-strip.js";
import type { TabInfo } from "./tab-types.js";

/** The strip with `closing` gone, each group they empty kept closed. */
export function closeKeepingGroups(
	strip: TabStrip<TabInfo>,
	closing: readonly TabInfo[],
): TabStrip<TabInfo> {
	return closeTabs(
		closeBlank(strip, closing),
		closing.filter(({ repoPath }) => repoPath !== null).map(({ id }) => id),
	);
}

/** The strip with a group's tabs gone and the group kept closed, unless blank
 *  tabs were all it held. */
export function closeWholeGroup(
	strip: TabStrip<TabInfo>,
	group: TabGroup,
): TabStrip<TabInfo> {
	const members = strip.tabs.filter(({ id }) => group.members.includes(id));

	return closeGroup(closeBlank(strip, members), group.id);
}

/** A blank tab holds no repository to reopen, so it leaves before its group
 *  closes and no closed group keeps one. */
function closeBlank(
	strip: TabStrip<TabInfo>,
	closing: readonly TabInfo[],
): TabStrip<TabInfo> {
	return closing
		.filter(({ repoPath }) => repoPath === null)
		.reduce((rest, { id }) => removeTab(rest, id), strip);
}

/**
 * The tabs of each group whose repositories failed to open, kept until the
 * group's last one fails and the group closes with all of them.
 */
export class FailedGroupTabs {
	readonly #groups = new Map<
		string,
		{ readonly order: readonly string[]; readonly tabs: readonly TabInfo[] }
	>();

	/** Every tab of the group that has failed, `tab` among them, in the order
	 *  the group had when its first one did. */
	add(group: TabGroup, tab: TabInfo): readonly TabInfo[] {
		const failing = this.#groups.get(group.id);
		const order = failing?.order ?? group.members;
		const tabs = [...(failing?.tabs ?? []), tab].sort(
			(a, b) => placeIn(order, a.id) - placeIn(order, b.id),
		);
		this.#groups.set(group.id, { order, tabs });

		return tabs;
	}

	forget(groupId: string): void {
		this.#groups.delete(groupId);
	}
}

/** A tab's place in the order, past the end for one that joined later. */
function placeIn(order: readonly string[], tabId: string): number {
	const index = order.indexOf(tabId);
	return index === -1 ? order.length : index;
}
