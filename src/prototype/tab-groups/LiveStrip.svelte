<script lang="ts">
// One live tab strip, wired to the tab group model the way App.svelte wires it,
// so every click, right-click, drag and key does what it does in the app.

import TabBar from "../../components/TabBar.svelte";
import {
	activeAfterClose,
	activeAfterFold,
	type ClosedGroup,
	closeGroup,
	forgetGroup,
	removeTab,
	reopenGroup,
	reveal,
	type TabGroup,
	type TabStrip,
	toggleFold,
	ungroup,
} from "../../lib/tab-groups.js";
import type { TabInfo } from "../../lib/tab-types.js";

type ClosedByName = Omit<ClosedGroup<TabInfo>, "tabs"> & {
	readonly tabs: readonly string[];
};

interface Props {
	names: readonly string[];
	groups: readonly TabGroup[];
	/** Closed groups, each by its tabs' names, its chip after the tab or
	 *  closed group `after` names. */
	closed?: readonly ClosedByName[];
	active: string;
	editing?: string | null;
}

let { names, groups, closed = [], active, editing = null }: Props = $props();

function tab(name: string): TabInfo {
	return { id: name, repoPath: null, repoName: name, dirty: false };
}

// svelte-ignore state_referenced_locally
let strip = $state<TabStrip<TabInfo>>({
	tabs: names.map(tab),
	groups,
	closed: closed.map((group) => ({ ...group, tabs: group.tabs.map(tab) })),
});
// svelte-ignore state_referenced_locally
let activeTabId = $state(active);
// svelte-ignore state_referenced_locally
let edited = $state<string | null>(editing);
let opened = 0;

function fold(groupId: string) {
	const next = activeAfterFold(strip, groupId, activeTabId);
	strip = toggleFold(strip, groupId);
	if (next === null) {
		opened += 1;
		const blank = { ...tab(`New Tab ${opened}`), repoName: "" };
		strip = { ...strip, tabs: [...strip.tabs, blank] };
		activeTabId = blank.id;
		return;
	}
	activeTabId = next;
}

function close(tabId: string) {
	const next = activeAfterClose(strip, tabId);
	strip = removeTab(strip, tabId);
	if (tabId === activeTabId && next !== null) activeTabId = next;
}

function closeGroupTabs(groupId: string) {
	const next = activeAfterFold(strip, groupId, activeTabId);
	strip = closeGroup(strip, groupId);
	if (next !== null) activeTabId = next;
	else openNew();
}

function reopen(groupId: string) {
	const group = strip.closed.find(({ id }) => id === groupId);
	if (group === undefined) return;

	strip = reopenGroup(strip, groupId, group.tabs);
	if (group.tabs[0]) activeTabId = group.tabs[0].id;
}

function activate(tabId: string) {
	strip = reveal(strip, tabId);
	activeTabId = tabId;
}

function openNew() {
	opened += 1;
	const blank = { ...tab(`New Tab ${opened}`), repoName: "" };
	strip = { ...strip, tabs: [...strip.tabs, blank] };
	activeTabId = blank.id;
}
</script>

<div class="flex h-topbar items-center bg-surface shadow-hairline rounded px-2">
	<TabBar
		tabs={strip.tabs}
		groups={strip.groups}
		closed={strip.closed}
		machines={[]}
		{activeTabId}
		bind:editing={edited}
		onactivate={activate}
		onclose={close}
		onnew={openNew}
		oncontextmenu={() => {}}
		onauxclose={close}
		onarrange={(arranged) => {
			strip = arranged;
		}}
		onungroup={(groupId) => {
			strip = ungroup(strip, groupId);
		}}
		onfold={fold}
		onclosegroup={closeGroupTabs}
		onreopen={reopen}
		onclosedmenu={(groupId) => {
			strip = forgetGroup(strip, groupId);
		}}
	/>
</div>
