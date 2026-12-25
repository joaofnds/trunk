import { closeGroup, closeTabs } from "./closed-groups.js";
import { removeTab } from "./tab-groups.js";
import type { TabGroup, TabStrip } from "./tab-strip.js";
import type { TabInfo } from "./tab-types.js";

export function closeKeepingGroups(
	strip: TabStrip<TabInfo>,
	closing: readonly TabInfo[],
): TabStrip<TabInfo> {
	return closeTabs(
		closeBlank(strip, closing),
		closing.filter(({ repoPath }) => repoPath !== null).map(({ id }) => id),
	);
}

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

export class FailedGroupTabs {
	readonly #groups = new Map<
		string,
		{ readonly order: readonly string[]; readonly tabs: readonly TabInfo[] }
	>();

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

function placeIn(order: readonly string[], tabId: string): number {
	const index = order.indexOf(tabId);
	return index === -1 ? order.length : index;
}
