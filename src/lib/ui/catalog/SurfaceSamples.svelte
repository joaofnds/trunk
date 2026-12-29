<script lang="ts" module>
const REPOS = ["trunk", "dotfiles"];
const MODES = ["Commit", "Amend", "Stash"];
const BRANCHES = ["main", "release", "feature/login"];
const LINES = [12, 13, 14];
const PANE_WIDTH = 240;
const PANE_MIN = 120;

const stay = () => undefined;
</script>

<script lang="ts">
import X from "@lucide/svelte/icons/x";
import Button from "../Button.svelte";
import Dialog from "../Dialog.svelte";
import GutterGrip from "../GutterGrip.svelte";
import HitArea from "../HitArea.svelte";
import Splitter from "../Splitter.svelte";
import Tab from "../Tab.svelte";
import TabStrip from "../TabStrip.svelte";
import ToastCard from "../ToastCard.svelte";
</script>

<section class="flex flex-col gap-3">
	<h2 data-catalog-text class="text-title font-semibold text-text-strong"
		>Tab</h2
	>
	<div class="bg-surface-raised">
		<TabStrip aria-label="Commit mode">
			{#each MODES as mode, index (mode)}
				<Tab selected={index === 1}><span data-catalog-text>{mode}</span></Tab>
			{/each}
		</TabStrip>
	</div>
	<div role="tablist" aria-label="Repositories" class="flex gap-1">
		{#each REPOS as repo, index (repo)}
			<div
				role="presentation"
				class={[
					"grid h-control shrink-0 rounded text-callout font-medium whitespace-nowrap",
					index === 0
						? "bg-surface-raised text-text-strong ring-1 ring-inset ring-border"
						: "text-text-muted hover:bg-hover hover:text-text",
				]}
			>
				<Tab variant="framed" selected={index === 0}>
					<span data-catalog-text>{repo}</span>
					{#snippet trailing()}
						<Button icon size="xs" variant="ghost" aria-label="Close {repo}"
							><X /></Button
						>
					{/snippet}
				</Tab>
			</div>
		{/each}
	</div>
</section>

<section class="flex flex-col gap-3">
	<h2 data-catalog-text class="text-title font-semibold text-text-strong"
		>ToastCard</h2
	>
	<div class="flex flex-col gap-2 self-start">
		<ToastCard><span data-catalog-text>Pushed main to origin</span></ToastCard>
		<ToastCard tone="danger"
			><span data-catalog-text>Push rejected: fetch first</span></ToastCard
		>
		<span data-catalog-labels class="contents">
			<ToastCard tone="danger" from="atlas"
				><span data-catalog-text>Could not pop the stash</span></ToastCard
			>
		</span>
	</div>
</section>

<section class="flex flex-col gap-3">
	<h2 data-catalog-text class="text-title font-semibold text-text-strong"
		>Dialog</h2
	>
	<div data-catalog-labels class="w-dialog-max">
		<Dialog variant="anchored" title="Reword Commit Message">
			<span data-catalog-text class="text-body">feat: add login</span>
			<span data-catalog-text class="text-body text-text-muted"
				>Checks the token before the session opens.</span
			>
		</Dialog>
	</div>
</section>

<section class="flex flex-col gap-3">
	<h2 data-catalog-text class="text-title font-semibold text-text-strong"
		>GutterGrip</h2
	>
	<div class="flex flex-col self-start bg-surface font-mono text-callout">
		{#each LINES as line (line)}
			<GutterGrip aria-label="Select line {line}">
				<span data-catalog-text class="px-2 text-text-subtle">{line}</span>
				<span data-catalog-text class="px-2 text-text-subtle">{line + 2}</span>
			</GutterGrip>
		{/each}
	</div>
</section>

<section class="flex flex-col gap-3">
	<h2 data-catalog-text class="text-title font-semibold text-text-strong"
		>HitArea</h2
	>
	<div class="flex items-center gap-4">
		<div class="h-control-sm rounded-full bg-accent-bg text-small text-accent">
			<HitArea aria-label="main" cursor="pointer" shape="pill"
				><span data-catalog-text class="px-2">main</span></HitArea
			>
		</div>
		<div
			class="grid h-control-sm w-control-sm place-items-center bg-surface-raised text-small text-text-muted"
		>
			<span data-catalog-text class="col-start-1 row-start-1">+2</span>
			<div class="col-start-1 row-start-1 size-full">
				<HitArea aria-label="main and 2 more" />
			</div>
		</div>
		<div
			role="menu"
			aria-label="Refs on this commit"
			class="rounded border border-border bg-surface-raised px-2 py-1"
		>
			{#each BRANCHES as branch (branch)}
				<div
					class="-mx-1 h-target rounded text-small font-medium whitespace-nowrap hover:bg-hover"
				>
					<HitArea
						role="menuitem"
						aria-label={branch}
						cursor="context-menu"
						shape="row"
						><span data-catalog-text class="px-1">{branch}</span></HitArea
					>
				</div>
			{/each}
		</div>
	</div>
</section>

<section class="flex flex-col gap-3">
	<h2 data-catalog-text class="text-title font-semibold text-text-strong"
		>Splitter</h2
	>
	<div class="grid grid-cols-4 gap-4">
		<div class="flex h-topbar bg-surface">
			<div class="flex-1"></div>
			<Splitter
				variant="pane"
				aria-label="Resize pane"
				value={PANE_WIDTH}
				min={PANE_MIN}
				onstep={stay}
			/>
			<div class="flex-1"></div>
		</div>
		<div class="flex h-topbar bg-surface">
			<div class="relative flex-1">
				<Splitter
					variant="column"
					aria-label="Resize column"
					value={PANE_WIDTH}
					min={PANE_MIN}
					onstep={stay}
				/>
			</div>
			<div class="flex-1"></div>
			<div class="relative flex-1">
				<Splitter
					variant="column-leading"
					aria-label="Resize trailing column"
					value={PANE_WIDTH}
					min={PANE_MIN}
					onstep={stay}
				/>
			</div>
		</div>
		<div class="flex h-topbar flex-col bg-surface">
			<div class="flex-1"></div>
			<Splitter
				variant="bar"
				aria-label="Resize form"
				value={PANE_WIDTH}
				min={PANE_MIN}
				onstep={stay}
			/>
			<div class="flex-1"></div>
		</div>
		<div class="flex h-topbar flex-col bg-surface">
			<div class="flex-1"></div>
			<Splitter variant="bar" fixed />
			<div class="flex-1"></div>
		</div>
	</div>
</section>
