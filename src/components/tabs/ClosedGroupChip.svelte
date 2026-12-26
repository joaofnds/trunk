<script lang="ts">
import FolderOpen from "@lucide/svelte/icons/folder-open";
import { groupLabel } from "../../lib/tabs/strip-labels.js";
import type { TabInfo } from "../../lib/tabs/tab-info.js";
import { type ClosedGroup, groupName } from "../../lib/tabs/tab-strip.js";
import Chip from "../../lib/ui/Chip.svelte";
import GroupName from "./GroupName.svelte";

interface Props {
	group: ClosedGroup<TabInfo>;
	slotKey: string;
	tabindex: number;
	onreopen: () => void;
	onmenu: (event: MouseEvent) => void;
}

const { group, slotKey, tabindex, onreopen, onmenu }: Props = $props();

const name = $derived(groupName(group));
</script>

<Chip
	tone="lane-hollow"
	{tabindex}
	aria-label="{groupLabel(group, group.tabs.length)}, closed"
	tooltip="Reopen {name || "group"}"
	data-shown={slotKey}
	onclick={onreopen}
	oncontextmenu={(event) => {
		event.preventDefault();
		onmenu(event);
	}}
	><FolderOpen size={12} aria-hidden="true" />
	{#if name}
		<GroupName {name} />
	{/if}<span class="font-regular">{group.tabs.length}</span></Chip
>
