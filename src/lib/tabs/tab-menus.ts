import { copyText } from "../clipboard.js";
import { popupMenu } from "../native-menu.js";
import { plural } from "../plural.js";
import { addToGroup } from "./tab-groups.js";
import { canMoveTab, moveTab } from "./tab-moves.js";
import { groupName, groupOf, type TabGroup } from "./tab-strip.js";
import type { TabInfo } from "./tab-types.js";
import type { WindowTabs } from "./window-tabs.svelte.js";

export async function showTabMenu(
	tabs: WindowTabs,
	tabId: string,
): Promise<void> {
	const path = tabs.find(tabId)?.repoPath;
	const own = groupOf(tabs.strip.groups, tabId);
	const otherGroups = tabs.strip.groups.filter((group) => group !== own);

	await popupMenu([
		[
			{ text: "Add to New Group", action: () => tabs.startGroup(tabId) },
			...otherGroups.map((group) => ({
				text: `Add to Group ${groupTitle(group, tabs.all)}`,
				action: () =>
					tabs.arrange(addToGroup(tabs.strip, { tabId, groupId: group.id })),
			})),
		],
		[
			{
				text: "Close Others",
				enabled: tabs.all.length > 1,
				action: () => tabs.closeOthers(tabId),
			},
			{ text: "Close All", action: () => tabs.closeAll() },
		],
		[
			{
				text: "Copy Path",
				enabled: Boolean(path),
				action: () => (path ? copyText(path) : undefined),
			},
		],
		[
			{
				text: "Move Left",
				enabled: canMoveTab(tabs.strip, tabId, -1),
				action: () => tabs.arrange(moveTab(tabs.strip, tabId, -1)),
			},
			{
				text: "Move Right",
				enabled: canMoveTab(tabs.strip, tabId, 1),
				action: () => tabs.arrange(moveTab(tabs.strip, tabId, 1)),
			},
		],
	]);
}

export async function showClosedGroupMenu(
	tabs: WindowTabs,
	groupId: string,
): Promise<void> {
	await popupMenu([
		[
			{ text: "Reopen Group", action: () => tabs.reopenGroup(groupId) },
			{ text: "Forget Group", action: () => tabs.forgetGroup(groupId) },
		],
	]);
}

/** A group's name in quotes, or for a group without one, as Chromium titles
 *  it: its first tab's name and how many tabs follow it. */
function groupTitle(group: TabGroup, tabs: readonly TabInfo[]): string {
	const name = groupName(group);
	if (name) return `"${name}"`;

	const first = tabs.find(({ id }) => id === group.members[0]);
	const others = group.members.length - 1;
	const title = `"${first?.repoName ?? ""}"`;
	if (others === 0) return title;

	return `${title} and ${plural(others, "Other Tab")}`;
}
