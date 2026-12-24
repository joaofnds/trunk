import {
	groupOf,
	type Identified,
	indexOf,
	type TabGroup,
	type TabStrip,
} from "./tab-strip.js";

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
	const sibling = [strip.tabs[index + 1], strip.tabs[index - 1]].find(
		(tab) => tab !== undefined && own?.members.includes(tab.id),
	);
	if (sibling !== undefined) return sibling.id;

	const shown = nearestShown(strip.tabs, index, hiddenTabs(strip.groups));
	return (shown ?? rest[Math.min(index, rest.length - 1)]).id;
}

/** The tab to activate when a group folds: the active one unless the group
 *  hides it, or null when no tab is left on show. */
export function activeAfterFold<T extends Identified>(
	strip: TabStrip<T>,
	{
		groupId,
		activeId,
	}: { readonly groupId: string; readonly activeId: string },
): string | null {
	const folding = strip.groups.find(({ id }) => id === groupId);
	if (folding === undefined || !folding.members.includes(activeId)) {
		return activeId;
	}

	const hidden = new Set([...hiddenTabs(strip.groups), ...folding.members]);
	const active = indexOf(strip.tabs, activeId);

	return nearestShown(strip.tabs, active, hidden)?.id ?? null;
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

function hiddenTabs(groups: readonly TabGroup[]): ReadonlySet<string> {
	return new Set(
		groups.filter(({ folded }) => folded).flatMap(({ members }) => members),
	);
}

/** The first tab on show to the right of the one at `index`, or else to its
 *  left. */
function nearestShown<T extends Identified>(
	tabs: readonly T[],
	index: number,
	hidden: ReadonlySet<string>,
): T | undefined {
	const shown = ({ id }: T) => !hidden.has(id);

	return (
		tabs.slice(index + 1).find(shown) ?? tabs.slice(0, index).findLast(shown)
	);
}
