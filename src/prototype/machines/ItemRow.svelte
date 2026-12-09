<script lang="ts">
import ArrowUp from "@lucide/svelte/icons/arrow-up";
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import Folder from "@lucide/svelte/icons/folder";
import FolderGit from "@lucide/svelte/icons/folder-git-2";
import GitBranch from "@lucide/svelte/icons/git-branch";
import Badge from "../../lib/ui/Badge.svelte";
import Button from "../../lib/ui/Button.svelte";
import FoldChevron from "../../lib/ui/FoldChevron.svelte";
import ListOption from "../../lib/ui/ListOption.svelte";
import StatusDot from "../../lib/ui/StatusDot.svelte";
import { standing } from "./mock.js";
import type { Composition, Item } from "./model.js";

interface Props {
	item: Item;
	composition: Composition;
	standings: Readonly<Record<string, string>>;
	selected: boolean;
	onchoose: () => void;
	onpoint: () => void;
	onfold: (path: string) => void;
}

let {
	item,
	composition,
	standings,
	selected,
	onchoose,
	onpoint,
	onfold,
}: Props = $props();

const SECTION = "px-3 pt-3 pb-1 text-caption text-text-subtle";
const showsPath = $derived(composition.detail !== "branch");
const showsBranch = $derived(composition.detail !== "path");
</script>

{#if item.kind === "section"}
	<div class={SECTION}>{item.label}</div>
{:else if item.kind === "local"}
	<ListOption
		layout="stack"
		{selected}
		onclick={onchoose}
		onmousemove={onpoint}
	>
		<span class="truncate text-body font-semibold">{item.name}</span>
		<span class="truncate text-callout text-text-muted">{item.path}</span>
	</ListOption>
{:else if item.kind === "machine"}
	{@const stands = standing(standings[item.machine])}
	<ListOption {selected} onclick={onchoose} onmousemove={onpoint}>
		<StatusDot tone={stands.tone} />
		<span class="flex min-w-0 flex-1 flex-col">
			<span class="flex items-baseline gap-2">
				<span class="truncate text-body font-semibold">{item.machine}</span>
				<span class="truncate text-callout text-text-muted"
					>{stands.label}</span
				>
			</span>
			{#if stands.advice}
				<span class="truncate text-callout text-text-subtle"
					>{stands.advice}</span
				>
			{/if}
		</span>
		{#if stands.sharing}
			<span class="shrink-0 text-text-subtle"><ChevronRight size={14} /></span>
		{/if}
	</ListOption>
{:else if item.kind === "repo"}
	{@const folds =
		composition.worktrees === "folded" && item.repo.worktrees.length > 0}
	<div class="flex items-center">
		<div class="min-w-0 flex-1">
			<ListOption
				layout={showsPath ? "stack" : "row"}
				{selected}
				onclick={onchoose}
				onmousemove={onpoint}
			>
				<span class="flex items-center gap-2">
					<span class="truncate text-body font-semibold">{item.repo.name}</span>
					{#if showsBranch}
						<span
							class="flex items-center gap-1 truncate text-callout text-text-muted"
							><GitBranch size={12} />{item.repo.branch}</span
						>
					{/if}
					{#if folds}
						<span class="ml-auto shrink-0"
							><Badge variant="label" tone="muted"
								>{item.repo.worktrees.length} worktrees</Badge
							></span
						>
					{/if}
				</span>
				{#if showsPath}
					<span class="truncate text-callout text-text-muted"
						>{item.repo.path}</span
					>
				{/if}
			</ListOption>
		</div>
		{#if folds}
			<span class="shrink-0 pr-2"
				><Button
					icon
					size="xs"
					variant="ghost"
					aria-label={item.unfolded ? "Fold worktrees" : "Unfold worktrees"}
					aria-expanded={item.unfolded}
					onclick={() => onfold(item.repo.path)}
					><FoldChevron open={item.unfolded} /></Button
				></span
			>
		{/if}
	</div>
{:else if item.kind === "worktree"}
	<ListOption {selected} onclick={onchoose} onmousemove={onpoint}>
		{#if item.indented}
			<span class="w-4 shrink-0"></span>
		{/if}
		<span class="shrink-0 text-text-subtle"><FolderGit size={14} /></span>
		<span class="truncate text-callout">{item.worktree.branch}</span>
		<span class="ml-auto shrink-0 truncate text-callout text-text-subtle">
			{#if !item.indented}
				{item.repo.name} ·
			{/if}
			{item.worktree.age}
		</span>
	</ListOption>
{:else if item.kind === "browse"}
	<ListOption {selected} onclick={onchoose} onmousemove={onpoint}>
		<span class="shrink-0 text-text-subtle"><Folder size={14} /></span>
		<span class="text-body">Browse folders on {item.machine}…</span>
	</ListOption>
{:else if item.kind === "up"}
	<ListOption {selected} onclick={onchoose} onmousemove={onpoint}>
		<span class="shrink-0 text-text-subtle"><ArrowUp size={14} /></span>
		<span class="text-body text-text-muted">Up to the enclosing folder</span>
	</ListOption>
{:else if item.kind === "folder"}
	<ListOption {selected} onclick={onchoose} onmousemove={onpoint}>
		<span class="shrink-0 text-text-subtle">
			{#if item.entry.repository}
				<FolderGit size={14} />
			{:else}
				<Folder size={14} />
			{/if}
		</span>
		<span class={["truncate text-body", item.entry.hidden && "text-text-muted"]}
			>{item.entry.name}</span
		>
		<span class="ml-auto shrink-0 text-callout text-text-subtle"
			>{item.entry.age}</span
		>
		{#if !item.entry.repository}
			<span class="shrink-0 text-text-subtle"><ChevronRight size={14} /></span>
		{/if}
	</ListOption>
{/if}
