<script lang="ts">
// The list a Machines surface shows, with the recent picker's keys: arrows
// move, Enter opens or goes in, Right unfolds or goes in, Backspace on an
// empty search goes back, Escape clears.

import Monitor from "@lucide/svelte/icons/monitor";
import { tick } from "svelte";
import Chip from "../../lib/ui/Chip.svelte";
import Keycap from "../../lib/ui/Keycap.svelte";
import TextField from "../../lib/ui/TextField.svelte";
import ItemRow from "./ItemRow.svelte";
import { parentOf, standing } from "./mock.js";
import {
	type Composition,
	type Item,
	itemsOf,
	selectable,
	type View,
} from "./model.js";

interface Props {
	view: View;
	/** The view Backspace stops at: the picker goes back to every Mac, a pane
	 *  that shows one Mac stops at it. */
	root: View;
	composition: Composition;
	standings: Readonly<Record<string, string>>;
	onopen: (tab: string) => void;
	onview?: (view: View) => void;
}

let {
	view = $bindable(),
	root,
	composition,
	standings,
	onopen,
	onview,
}: Props = $props();

let query = $state("");
let highlighted = $state(0);
let unfolded = $state(new Set<string>());
let input = $state<HTMLInputElement | null>(null);

const items = $derived(itemsOf(view, query, composition, unfolded));
const choices = $derived(
	items
		.map((item, index) => ({ item, index }))
		.filter(({ item }) => selectable(item)),
);
const current = $derived(
	choices[Math.min(highlighted, choices.length - 1)]?.item,
);

const placeholder = $derived(
	view.kind === "all"
		? "Search repositories and Macs"
		: view.kind === "machine"
			? `Search ${view.machine}`
			: `Filter ${view.path}`,
);

async function go(next: View) {
	view = next;
	onview?.(next);
	query = "";
	highlighted = 0;
	await tick();
	input?.focus();
}

function fold(path: string) {
	const next = new Set(unfolded);
	if (next.has(path)) next.delete(path);
	else next.add(path);
	unfolded = next;
}

function choose(item: Item) {
	switch (item.kind) {
		case "local":
			onopen(item.name);
			return;
		case "machine":
			if (standing(standings[item.machine]).sharing)
				go({ kind: "machine", machine: item.machine });
			return;
		case "repo":
			onopen(`${item.repo.name} · ${item.machine}`);
			return;
		case "worktree":
			onopen(`${item.worktree.name} · ${item.machine}`);
			return;
		case "browse":
			go({ kind: "browse", machine: item.machine, path: "~" });
			return;
		case "up":
			go({ kind: "browse", machine: item.machine, path: parentOf(item.path) });
			return;
		case "folder":
			if (item.entry.repository) onopen(`${item.entry.name} · ${item.machine}`);
			else
				go({
					kind: "browse",
					machine: item.machine,
					path: `${item.path}/${item.entry.name}`,
				});
			return;
	}
}

function back() {
	if (view.kind === "browse") {
		if (view.path !== "~") go({ ...view, path: parentOf(view.path) });
		else go({ kind: "machine", machine: view.machine });
		return;
	}
	if (view.kind === "machine" && root.kind === "all") go({ kind: "all" });
}

function keydown(event: KeyboardEvent) {
	switch (event.key) {
		case "ArrowDown":
			event.preventDefault();
			highlighted = Math.min(highlighted + 1, choices.length - 1);
			return;
		case "ArrowUp":
			event.preventDefault();
			highlighted = Math.max(highlighted - 1, 0);
			return;
		case "Enter":
			event.preventDefault();
			if (current) choose(current);
			return;
		case "ArrowRight":
			if (query !== "" || !current) return;
			event.preventDefault();
			if (current.kind === "repo" && composition.worktrees === "folded")
				fold(current.repo.path);
			else if (current.kind === "folder" && !current.entry.repository)
				choose(current);
			return;
		case "Backspace":
			if (query !== "") return;
			event.preventDefault();
			back();
			return;
		case "Escape":
			event.preventDefault();
			query = "";
			return;
	}
}

const HINTS: Record<View["kind"], [string, string][]> = {
	all: [
		["↵", "open"],
		["esc", "clear"],
	],
	machine: [
		["↵", "open in a tab"],
		["→", "worktrees"],
		["⌫", "back"],
	],
	browse: [
		["↵", "open or go in"],
		["⌫", "up"],
		["⌘⇧.", "hidden"],
	],
};
</script>

<div class="flex min-w-0 flex-col">
	<div class="flex items-center gap-2 pl-3">
		{#if view.kind !== "all"}
			<Chip variant="label" tone="neutral"
				><Monitor size={12} />{view.machine}</Chip
			>
		{/if}
		{#if view.kind === "browse"}
			<span class="shrink-0 text-callout text-text-muted">{view.path}</span>
		{/if}
		<div class="min-w-0 flex-1">
			<TextField
				variant="palette"
				bind:ref={input}
				bind:value={query}
				onkeydown={keydown}
				aria-label={placeholder}
				{placeholder}
			/>
		</div>
	</div>
	<div
		role="listbox"
		aria-label={placeholder}
		class="flex max-h-dropdown-max flex-col overflow-y-auto pb-1"
	>
		{#each items as item, index (index)}
			{@const choice = choices.findIndex((c) => c.index === index)}
			<ItemRow
				{item}
				{composition}
				{standings}
				selected={choice !== -1 &&
					choice === Math.min(highlighted, choices.length - 1)}
				onchoose={() => choose(item)}
				onpoint={() => (highlighted = choice)}
				onfold={fold}
			/>
		{/each}
		{#if choices.length === 0}
			<p class="px-4 py-6 text-center text-body text-text-muted">No matches</p>
		{/if}
	</div>
	<div
		class="flex items-center gap-4 border-t border-border px-3 py-2 text-callout text-text-subtle"
	>
		{#each HINTS[view.kind] as [key, does] (does)}
			<span class="flex items-center gap-1"><Keycap>{key}</Keycap>{does}</span>
		{/each}
	</div>
</div>
