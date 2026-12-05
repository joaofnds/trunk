<script lang="ts">
import { tick } from "svelte";
import { displayPath } from "../lib/path.js";
import { filterRecents } from "../lib/recent-filter.js";
import {
	clampHighlightedIdx,
	nextHighlightedIdx,
	pickerKeyAction,
} from "../lib/recent-picker-keys.js";
import { getRecentRepos, type RecentRepo } from "../lib/store.js";
import Button from "../lib/ui/Button.svelte";
import Dialog from "../lib/ui/Dialog.svelte";
import ListOption from "../lib/ui/ListOption.svelte";
import TextField from "../lib/ui/TextField.svelte";

interface Props {
	open: boolean;
	openingName?: string;
	onpick: (choice?: RecentRepo) => void;
	onclose: () => void;
}

let { open: visible, openingName, onpick, onclose }: Props = $props();

let query = $state("");
let recents = $state<RecentRepo[]>([]);
let resolvedPaths = $state<Record<string, string>>({});
let highlightedIdx = $state(0);
let loading = $state(false);
let inputEl: HTMLInputElement | undefined = $state();
let listEl: HTMLDivElement | undefined = $state();

const filtered = $derived(filterRecents(recents, query));

$effect(() => {
	if (!visible) return;
	(async () => {
		loading = true;
		query = "";
		highlightedIdx = 0;

		recents = await getRecentRepos();
		loading = false;
		await tick();
		inputEl?.focus();
	})();
});

// Lazily tildify paths for display.
$effect(() => {
	for (const repo of recents) {
		if (!(repo.path in resolvedPaths)) {
			displayPath(repo.path).then((p) => {
				resolvedPaths[repo.path] = p;
			});
		}
	}
});

// Keep highlight in bounds as the filter shrinks.
$effect(() => {
	highlightedIdx = clampHighlightedIdx(highlightedIdx, filtered.length);
});

function scrollHighlightedIntoView() {
	const row = listEl?.children[highlightedIdx];
	if (row instanceof HTMLElement) {
		row.scrollIntoView({ block: "nearest" });
	}
}

function handleKeydown(e: KeyboardEvent) {
	const { action, preventDefault } = pickerKeyAction({
		key: e.key,
		queryEmpty: query.length === 0,
	});
	if (preventDefault) e.preventDefault();

	switch (action.kind) {
		case "highlight-down":
			highlightedIdx = nextHighlightedIdx(
				"down",
				highlightedIdx,
				filtered.length,
			);
			scrollHighlightedIntoView();
			return;
		case "highlight-up":
			highlightedIdx = nextHighlightedIdx(
				"up",
				highlightedIdx,
				filtered.length,
			);
			scrollHighlightedIntoView();
			return;
		case "pick": {
			const target = filtered[highlightedIdx];
			if (target) onpick(target);
			return;
		}
		case "close":
			onclose();
			return;
		case "ignore":
			return;
	}
}
</script>

{#if visible}
	<Dialog variant="palette" title="Open a recent repository" oncancel={onclose}>
		<TextField
			variant="palette"
			{@attach (el: HTMLInputElement) => {
				inputEl = el;
			}}
			bind:value={query}
			onkeydown={handleKeydown}
			aria-label="Search recent repositories"
			placeholder="Search recent repositories"
		/>
		<div role="status" class="text-callout text-text-subtle">
			{#if openingName}
				<p class="truncate px-3 py-2">Opening {openingName}…</p>
			{/if}
		</div>

		{#if loading}
			<!-- intentionally empty body while pruning -->
		{:else if recents.length === 0}
			<div class="flex flex-col items-center gap-3 px-4 py-6">
				<p class="text-body text-text-muted">No recent repositories</p>
				<Button variant="primary" size="lg" onclick={() => onpick()}>
					Open Repository
				</Button>
			</div>
		{:else if filtered.length === 0}
			<div class="px-4 py-6 text-body text-center text-text-muted">
				No matches
			</div>
		{:else}
			<div
				bind:this={listEl}
				role="listbox"
				aria-label="Recent repositories"
				class="flex flex-col py-1 max-h-dropdown-max overflow-y-auto"
			>
				{#each filtered as repo, idx (repo.path)}
					{@const dp = resolvedPaths[repo.path] ?? repo.path}
					<ListOption
						layout="stack"
						selected={idx === highlightedIdx}
						onmousemove={() => (highlightedIdx = idx)}
						onclick={() => onpick(repo)}
					>
						<span class="text-body font-semibold truncate text-text"
							>{repo.name}</span
						>
						<span class="text-callout truncate text-text-muted">{dp}</span>
					</ListOption>
				{/each}
			</div>
		{/if}
	</Dialog>
{/if}
