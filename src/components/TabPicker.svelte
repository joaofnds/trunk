<script lang="ts">
import Check from "@lucide/svelte/icons/check";
import ChevronDown from "@lucide/svelte/icons/chevron-down";
import { onMount } from "svelte";
import { filterShortcut } from "../lib/filter-shortcut.js";
import { repositoryParent } from "../lib/path.js";
import { groupName, groupOf, type TabGroup } from "../lib/tab-groups.js";
import type { TabInfo } from "../lib/tab-types.js";
import Button from "../lib/ui/Button.svelte";
import Chip from "../lib/ui/Chip.svelte";
import { isUpdateFrozen } from "../lib/updates-lifecycle.js";
import FindPalette from "./FindPalette.svelte";

interface Props {
	tabs: readonly TabInfo[];
	groups: readonly TabGroup[];
	activeTabId: string;
	onactivate: (tabId: string) => void;
}

let { tabs, groups, activeTabId, onactivate }: Props = $props();

let open = $state(false);

onMount(
	() =>
		filterShortcut(document.body, () => {
			if (!isUpdateFrozen()) open = true;
		}).destroy,
);

const entries = $derived.by(() => {
	const counts = new Map<string, number>();
	for (const { repoName } of tabs) {
		counts.set(repoName, (counts.get(repoName) ?? 0) + 1);
	}

	return tabs.map((tab) => {
		const group = groupOf(groups, tab.id);
		const label = group ? groupName(group) || "Unnamed group" : "Ungrouped";
		const name = tab.repoName || "New Tab";
		const path = tab.repoPath;
		const parent =
			path && counts.get(tab.repoName) !== 1
				? repositoryParent(path, path)
				: "";
		return { tab, group, label, name, parent };
	});
});

function find(query: string) {
	const needle = query.trim().toLowerCase();
	return entries.filter(({ label, name, parent }) =>
		`${label} / ${name} ${parent}`.toLowerCase().includes(needle),
	);
}

function rowLabel({ tab, name, label, parent }: (typeof entries)[number]) {
	return [
		name,
		parent,
		label,
		tab.dirty && "uncommitted changes",
		tab.id === activeTabId && "current tab",
	]
		.filter(Boolean)
		.join(", ");
}
</script>

<Button
	icon
	variant="ghost"
	aria-label="Search tabs"
	tooltip="Search tabs (/)"
	aria-keyshortcuts="/"
	aria-haspopup="dialog"
	aria-expanded={open}
	onclick={() => (open = true)}
>
	<ChevronDown size={14} aria-hidden="true" />
</Button>

{#if open}
	<FindPalette
		title="Open tabs"
		label="Search tabs"
		placeholder="Find a repository or group…"
		listLabel="Matching tabs"
		{find}
		keyOf={({ tab }) => tab.id}
		empty="No matching tabs"
		{rowLabel}
		onchoose={({ tab }) => {
			open = false;
			onactivate(tab.id);
		}}
		oncancel={() => (open = false)}
	>
		{#snippet row({ tab, group, name, label, parent })}
			<span class="truncate" title={tab.repoPath ?? name}>{name}</span>
			{#if tab.dirty}
				<span
					class="dirty shrink-0 rounded-full bg-accent"
					aria-hidden="true"
				></span>
			{/if}
			{#if parent}
				<span class="truncate text-small text-text-muted" title={parent}
					>{parent}</span
				>
			{/if}
			{#if tab.id === activeTabId}
				<Check size={14} class="shrink-0" aria-hidden="true" />
			{/if}
			{#if group}
				<span
					class="ml-auto flex min-w-0"
					style:--lane={`var(--lane-${group.color})`}
				>
					<Chip variant="label" tone="lane" truncate><span>{label}</span></Chip>
				</span>
			{/if}
		{/snippet}
		{#snippet footer()}
			<span class="flex-1">Open tabs</span>
			<Button
				variant="ghost"
				size="base"
				onclick={(event) => {
					event.currentTarget.closest("dialog")?.close();
					open = false;
				}}
				>Close</Button
			>
		{/snippet}
	</FindPalette>
{/if}

<style>
.dirty {
	width: 0.5em;
	height: 0.5em;
}
</style>
