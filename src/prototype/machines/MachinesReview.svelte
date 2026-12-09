<script lang="ts">
// Three ways to reach the user's other Macs (#272), drawn with the app's own
// primitives over mock machines, so João picks one from what it looks like.

import ArrowUp from "@lucide/svelte/icons/arrow-up";
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import Folder from "@lucide/svelte/icons/folder";
import FolderGit from "@lucide/svelte/icons/folder-git-2";
import GitBranch from "@lucide/svelte/icons/git-branch";
import Monitor from "@lucide/svelte/icons/monitor";
import Button from "../../lib/ui/Button.svelte";
import Chip from "../../lib/ui/Chip.svelte";
import Keycap from "../../lib/ui/Keycap.svelte";
import ListOption from "../../lib/ui/ListOption.svelte";
import StatusDot, { type StatusDotTone } from "../../lib/ui/StatusDot.svelte";
import TextField from "../../lib/ui/TextField.svelte";

interface Machine {
	name: string;
	tone: StatusDotTone;
	state: string;
	/** What to do there, for a state the user has to change. */
	advice?: string;
}

const machines: readonly Machine[] = [
	{ name: "joaofnds-delta", tone: "on", state: "Sharing · 14 repositories" },
	{
		name: "joaofnds-delta-rex",
		tone: "attention",
		state: "Not sharing",
		advice: "Turn on Sharing in Trunk's Settings there",
	},
	{ name: "joaofnds-uscca", tone: "off", state: "Offline · seen 15 days ago" },
];

const states: readonly Machine[] = [
	{ name: "joaofnds-delta", tone: "on", state: "Sharing · 14 repositories" },
	{ name: "joaofnds-delta", tone: "busy", state: "Asking…" },
	{
		name: "joaofnds-delta-rex",
		tone: "attention",
		state: "Not sharing",
		advice: "Turn on Sharing in Trunk's Settings there",
	},
	{
		name: "joaofnds-delta",
		tone: "fault",
		state: "Runs Trunk 0.79.1",
		advice: "Older than this Mac's 0.79.2. Open Trunk there to update it",
	},
	{
		name: "joaofnds-delta",
		tone: "fault",
		state: "Did not answer",
		advice: "Trunk's background service there stopped",
	},
	{ name: "joaofnds-uscca", tone: "off", state: "Offline · seen 15 days ago" },
];

interface Repository {
	name: string;
	path: string;
	branch: string;
	worktrees?: readonly { name: string; branch: string; age: string }[];
}

const deltaRepos: readonly Repository[] = [
	{
		name: "dotfiles",
		path: "~/code/dotfiles",
		branch: "main",
		worktrees: [
			{ name: "t3-003a61e2", branch: "t3/fix-zsh-prompt", age: "4 min ago" },
			{ name: "t3-9f1c22d0", branch: "t3/brew-bundle", age: "1 h ago" },
		],
	},
	{ name: "trunk", path: "~/code/trunk", branch: "main" },
	{ name: "atlas", path: "~/code/atlas", branch: "feat/search" },
];

const localRecents = [
	{ name: "trunk", path: "~/code/trunk" },
	{ name: "atlas", path: "joaofnds-delta · ~/code/atlas" },
	{ name: "backlog", path: "~/code/backlog" },
];

const folders = [
	{ name: "t3-003a61e2", repository: true, age: "4 min ago" },
	{ name: "t3-9f1c22d0", repository: true, age: "1 h ago" },
	{ name: "t3-77ab01c4", repository: true, age: "yesterday" },
	{ name: "scratch", repository: false, age: "3 days ago" },
];

const PALETTE =
	"keyed-list flex flex-col overflow-hidden w-dialog-max max-w-full rounded border border-border text-text bg-surface-raised";
const SECTION = "px-3 pt-3 pb-1 text-caption text-text-subtle";
</script>

{#snippet machineRow(machine: Machine, selected: boolean)}
	<ListOption {selected}>
		<StatusDot tone={machine.tone} />
		<span class="flex min-w-0 flex-1 flex-col">
			<span class="flex items-baseline gap-2">
				<span class="truncate text-body font-semibold">{machine.name}</span>
				<span class="truncate text-callout text-text-muted"
					>{machine.state}</span
				>
			</span>
			{#if machine.advice}
				<span class="truncate text-callout text-text-subtle"
					>{machine.advice}</span
				>
			{/if}
		</span>
		{#if machine.tone === "on"}
			<span class="shrink-0 text-text-subtle"><ChevronRight size={14} /></span>
		{/if}
	</ListOption>
{/snippet}

{#snippet repositoryRows(selectedIndex: number)}
	{#each deltaRepos as repo, index (repo.path)}
		<ListOption layout="stack" selected={index === selectedIndex}>
			<span class="flex items-baseline gap-2">
				<span class="truncate text-body font-semibold">{repo.name}</span>
				<span
					class="flex items-center gap-1 truncate text-callout text-text-muted"
					><GitBranch size={12} />{repo.branch}</span
				>
			</span>
			<span class="truncate text-callout text-text-muted">{repo.path}</span>
		</ListOption>
		{#each repo.worktrees ?? [] as worktree (worktree.name)}
			<ListOption>
				<span class="w-4 shrink-0"></span>
				<span class="shrink-0 text-text-subtle"><FolderGit size={14} /></span>
				<span class="truncate text-callout">{worktree.branch}</span>
				<span class="ml-auto shrink-0 text-callout text-text-subtle"
					>{worktree.name} · {worktree.age}</span
				>
			</ListOption>
		{/each}
	{/each}
{/snippet}

{#snippet keys(hints: readonly [string, string][])}
	<div
		class="flex items-center gap-4 border-t border-border px-3 py-2 text-callout text-text-subtle"
	>
		{#each hints as [key, does] (does)}
			<span class="flex items-center gap-1"><Keycap>{key}</Keycap>{does}</span>
		{/each}
	</div>
{/snippet}

<main class="flex flex-col gap-6 rounded bg-bg p-6 text-text">
	<header class="flex flex-col gap-1">
		<h1 class="text-title font-semibold">Machines: three ways in</h1>
		<p class="text-body text-text-muted">
			Mock data. Each option lists your other Macs with how each stands, lists a
			sharing Mac's recent repositories with their worktrees, and lets you
			browse its folders.
		</p>
	</header>

	<section class="flex flex-col gap-3">
		<h2 class="text-body font-semibold"
			>A. Inside Cmd+R, the picker you already use</h2
		>
		<p class="text-callout text-text-muted">
			Your Macs sit under your recent repositories. Enter on a Mac shows its
			repositories in the same picker, and Backspace on an empty search goes
			back.
		</p>
		<div class="flex flex-wrap items-start gap-6">
			<div class={PALETTE}>
				<TextField
					variant="palette"
					aria-label="Search"
					placeholder="Search repositories and Macs"
				/>
				<div
					role="listbox"
					aria-label="Recent and machines"
					class="flex flex-col pb-1"
				>
					<div class={SECTION}>Recent</div>
					{#each localRecents as recent, index (recent.name)}
						<ListOption layout="stack" selected={index === 0}>
							<span class="truncate text-body font-semibold"
								>{recent.name}</span
							>
							<span class="truncate text-callout text-text-muted"
								>{recent.path}</span
							>
						</ListOption>
					{/each}
					<div class={SECTION}>Machines</div>
					{#each machines as machine (machine.name)}
						{@render machineRow(machine, false)}
					{/each}
				</div>
				{@render keys([
					["↵", "open"],
					["esc", "close"],
				])}
			</div>

			<div class={PALETTE}>
				<div class="flex items-center gap-2 pl-3">
					<Chip variant="label" tone="neutral"
						><Monitor size={12} />joaofnds-delta</Chip
					>
					<div class="min-w-0 flex-1">
						<TextField
							variant="palette"
							aria-label="Search joaofnds-delta"
							placeholder="Search joaofnds-delta"
						/>
					</div>
				</div>
				<div
					role="listbox"
					aria-label="Repositories on joaofnds-delta"
					class="flex flex-col pb-1"
				>
					<div class={SECTION}>Recent on joaofnds-delta</div>
					{@render repositoryRows(0)}
					<ListOption>
						<span class="shrink-0 text-text-subtle"><Folder size={14} /></span>
						<span class="text-body">Browse folders on joaofnds-delta…</span>
					</ListOption>
				</div>
				{@render keys([
					["↵", "open in a tab"],
					["⌫", "all Macs"],
					["esc", "close"],
				])}
			</div>
		</div>
	</section>

	<section class="flex flex-col gap-3">
		<h2 class="text-body font-semibold"
			>B. A Machines window of its own, Cmd+Shift+M</h2
		>
		<p class="text-callout text-text-muted">
			Macs on the left, the chosen Mac's repositories on the right. More room
			for worktrees and states, one more shortcut to learn.
		</p>
		<div
			class="flex w-full overflow-hidden rounded border border-border bg-surface-raised"
		>
			<div
				role="listbox"
				aria-label="Machines"
				class="keyed-list flex w-dialog-min shrink-0 flex-col border-r border-border py-1"
			>
				<div class={SECTION}>Your Macs</div>
				{#each machines as machine, index (machine.name)}
					{@render machineRow(machine, index === 0)}
				{/each}
			</div>
			<div class="flex min-w-0 flex-1 flex-col">
				<TextField
					variant="palette"
					aria-label="Search joaofnds-delta"
					placeholder="Search joaofnds-delta"
				/>
				<div
					role="listbox"
					aria-label="Repositories"
					class="flex flex-col pb-1"
				>
					{@render repositoryRows(-1)}
				</div>
				<div
					class="mt-auto flex justify-end gap-2 border-t border-border px-3 py-2"
				>
					<Button size="base">Browse Folders…</Button>
					<Button size="base" variant="primary">Open</Button>
				</div>
			</div>
		</div>
	</section>

	<section class="flex flex-col gap-3">
		<h2 class="text-body font-semibold"
			>C. On the empty window, beside your recent repositories</h2
		>
		<p class="text-callout text-text-muted">
			A new tab shows each Mac with its latest repositories. Seen without
			asking, but only where a window is empty.
		</p>
		<div
			class="grid w-full grid-cols-2 gap-6 rounded border border-border bg-surface p-6"
		>
			<div class="flex flex-col gap-1">
				<h3 class="text-callout font-semibold text-text-muted">On this Mac</h3>
				{#each localRecents as recent (recent.name)}
					<ListOption layout="stack" highlight="hover">
						<span class="truncate text-body font-semibold">{recent.name}</span>
						<span class="truncate text-callout text-text-muted"
							>{recent.path}</span
						>
					</ListOption>
				{/each}
			</div>
			<div class="flex flex-col gap-1">
				<h3 class="text-callout font-semibold text-text-muted"
					>On your other Macs</h3
				>
				{#each machines as machine (machine.name)}
					<div class="flex items-center gap-2 px-3 pt-2">
						<StatusDot tone={machine.tone} />
						<span class="text-body font-semibold">{machine.name}</span>
						<span class="truncate text-callout text-text-muted"
							>{machine.state}</span
						>
					</div>
					{#if machine.tone === "on"}
						{#each deltaRepos.slice(0, 2) as repo (repo.path)}
							<ListOption highlight="hover">
								<span class="w-2 shrink-0"></span>
								<span class="truncate text-body">{repo.name}</span>
								<span class="ml-auto truncate text-callout text-text-muted"
									>{repo.branch}</span
								>
							</ListOption>
						{/each}
						<ListOption highlight="hover">
							<span class="w-2 shrink-0"></span>
							<span class="text-callout text-accent"
								>All on {machine.name}…</span
							>
						</ListOption>
					{:else if machine.advice}
						<p class="px-3 pl-6 text-callout text-text-subtle"
							>{machine.advice}</p
						>
					{/if}
				{/each}
			</div>
		</div>
	</section>

	<section class="flex flex-col gap-3">
		<h2 class="text-body font-semibold"
			>Every option: browsing a Mac's folders</h2
		>
		<p class="text-callout text-text-muted">
			Newest first, repositories and worktrees marked, hidden folders on demand,
			a typed path with Cmd+Shift+G.
		</p>
		<div class={PALETTE}>
			<div class="flex items-center gap-2 border-b border-border px-3 py-2">
				<Button size="sm" variant="ghost" icon aria-label="Up one folder"
					><ArrowUp size={14} /></Button
				>
				<Chip variant="label" tone="neutral"
					><Monitor size={12} />joaofnds-delta</Chip
				>
				<span class="truncate text-callout text-text-muted"
					>~/.t3/worktrees/dotfiles</span
				>
			</div>
			<div role="listbox" aria-label="Folders" class="flex flex-col py-1">
				{#each folders as folder, index (folder.name)}
					<ListOption selected={index === 0}>
						<span class="shrink-0 text-text-subtle">
							{#if folder.repository}
								<FolderGit size={14} />
							{:else}
								<Folder size={14} />
							{/if}
						</span>
						<span class="truncate text-body">{folder.name}</span>
						<span class="ml-auto shrink-0 text-callout text-text-subtle"
							>{folder.age}</span
						>
					</ListOption>
				{/each}
			</div>
			{@render keys([
				["↵", "open"],
				["→", "go in"],
				["⌘⇧.", "hidden"],
			])}
		</div>
	</section>

	<section class="flex flex-col gap-3">
		<h2 class="text-body font-semibold">Every option: how a Mac stands</h2>
		<div class={PALETTE}>
			<div role="listbox" aria-label="States" class="flex flex-col py-1">
				{#each states as machine, index (index)}
					{@render machineRow(machine, false)}
				{/each}
			</div>
		</div>
	</section>
</main>
