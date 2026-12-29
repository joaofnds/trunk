<script lang="ts" module>
import type { RowReveal, RowTone, RowVariant } from "../Row.svelte";

const FILES = ["src/main.rs", "src/lib.rs", "Cargo.toml"];
const REPOS = ["trunk", "dotfiles"];
const STRATEGIES = ["Fetch", "Fast-forward only", "Pull (rebase)"];
const LIST_ROWS: readonly RowVariant[] = [
	"inset",
	"flush",
	"entry",
	"item",
	"parent",
];
const BAR_ROWS: readonly RowVariant[] = ["header", "band"];
const FRAMED_ROWS: readonly RowVariant[] = ["title", "divider", "fill"];
const ROW_TONES: readonly RowTone[] = ["plain", "muted", "current"];
const ROW_REVEALS: readonly RowReveal[] = ["hover", "fade", "pointer"];
const BRANCHES = ["main", "release", "feature/login"];
</script>

<script lang="ts">
import Eye from "@lucide/svelte/icons/eye";
import Plus from "@lucide/svelte/icons/plus";
import { treeIndent } from "../../chrome-heights.js";
import ListOption from "../ListOption.svelte";
import Popover from "../Popover.svelte";
import Row from "../Row.svelte";
import RowAction from "../RowAction.svelte";
</script>

<section class="flex flex-col gap-3">
	<h2 data-catalog-text class="text-title font-semibold text-text-strong"
		>Row</h2
	>
	{#snippet eye()}
		<RowAction aria-label="Hide"><Eye /></RowAction>
	{/snippet}
	{#snippet stagingNow()}
		<RowAction busy tone="success" aria-label="Stage"><Plus /></RowAction>
	{/snippet}
	<div class="grid grid-cols-3 gap-4">
		<div class="flex flex-col gap-1 bg-surface py-1">
			{#each LIST_ROWS as variant (variant)}
				<Row {variant}><span data-catalog-text>{variant}</span></Row>
			{/each}
			{#each ROW_REVEALS as reveal (reveal)}
				<Row actions={eye} {reveal}
					><span data-catalog-text>{reveal}</span></Row
				>
			{/each}
			{#each ["label", "detail"] as const as actionsLine (actionsLine)}
				<Row variant="entry" actions={eye} {actionsLine} reveal="always"
					><span data-catalog-text>entry</span>
					{#snippet detail()}
						<span data-catalog-text>detail</span>
					{/snippet}</Row
				>
			{/each}
		</div>
		<div class="flex flex-col gap-1 bg-surface py-1">
			{#each ROW_TONES as tone (tone)}
				<Row {tone} actions={eye} reveal="always"
					><span data-catalog-text>{tone}</span></Row
				>
			{/each}
			<Row busy actions={stagingNow} reveal="always"
				><span data-catalog-text>busy</span></Row
			>
			<div role="listbox" aria-label="Branches" class="flex flex-col">
				{#each BRANCHES as branch, index (branch)}
					<Row variant="item" role="option" selected={index === 1}
						><span data-catalog-text>{branch}</span></Row
					>
				{/each}
			</div>
			<div role="tree" aria-label="Files" class="flex flex-col">
				<Row variant="parent" role="treeitem"
					><span data-catalog-text>src</span></Row
				>
				{#each FILES as file (file)}
					<Row variant="item" role="treeitem" indent={treeIndent(1)}
						><span data-catalog-text>{file}</span></Row
					>
				{/each}
			</div>
		</div>
		<div class="flex flex-col gap-1 bg-surface py-1">
			{#each BAR_ROWS as variant (variant)}
				<Row {variant} actions={eye} reveal="always" wrapActions
					><span data-catalog-text class="text-callout">{variant}</span></Row
				>
			{/each}
			{#each FRAMED_ROWS as variant (variant)}
				<div class="h-bar">
					<Row
						{variant}
						actions={variant === "divider" ? eye : undefined}
						reveal="always"
						><span data-catalog-text>{variant}</span></Row
					>
				</div>
			{/each}
		</div>
	</div>
</section>

<section class="flex flex-col gap-3">
	<h2 data-catalog-text class="text-title font-semibold text-text-strong"
		>ListOption</h2
	>
	<div class="flex gap-4">
		<div role="listbox" aria-label="Files" class="flex-1 text-callout">
			{#each FILES as file, index (file)}
				<ListOption selected={index === 1}
					><span data-catalog-text>{file}</span></ListOption
				>
			{/each}
		</div>
		<div role="listbox" aria-label="Recent repositories" class="flex-1">
			{#each REPOS as repo, index (repo)}
				<ListOption layout="stack" highlight="hover" selected={index === 0}>
					<span data-catalog-text class="text-body font-semibold text-text"
						>{repo}</span
					>
					<span data-catalog-text class="text-callout text-text-muted"
						>~/code/{repo}</span
					>
				</ListOption>
			{/each}
		</div>
		<div class="flex-1 text-callout">
			<Popover role="menu" aria-label="Pull options">
				{#each STRATEGIES as strategy (strategy)}
					<ListOption role="menuitem"
						><span data-catalog-text>{strategy}</span></ListOption
					>
				{/each}
			</Popover>
		</div>
	</div>
</section>
