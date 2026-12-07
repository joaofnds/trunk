<script lang="ts">
// One live tab strip, wired to the tab group model the way App.svelte wires it,
// so every click, right-click, drag and key does what it does in the app.

import TabBar from "../../components/TabBar.svelte";
import {
	activeAfterClose,
	activeAfterFold,
	repair,
	reveal,
	type TabGroup,
	type TabStrip,
	toggleFold,
} from "../../lib/tab-groups.js";
import type { TabInfo } from "../../lib/tab-types.js";

interface Props {
	names: readonly string[];
	groups: readonly TabGroup[];
	active: string;
	editing?: string | null;
}

let { names, groups, active, editing = null }: Props = $props();

function tab(name: string): TabInfo {
	return { id: name, repoPath: null, repoName: name, dirty: false };
}

// svelte-ignore state_referenced_locally
let strip = $state<TabStrip<TabInfo>>({
	tabs: names.map(tab),
	groups,
	closed: [],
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
	strip = repair({
		...strip,
		tabs: strip.tabs.filter(({ id }) => id !== tabId),
	});
	if (tabId === activeTabId && next !== null) activeTabId = next;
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
		onfold={fold}
	/>
</div>
