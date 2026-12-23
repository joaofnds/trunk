<script lang="ts">
import type { SplitRow } from "../../lib/diff/rendered-blocks.js";
import type { RenderedChanges } from "../../lib/diff/rendered-changes.svelte.js";
import type { BlockSource } from "../../lib/markdown.js";
import type { createHorizontalScrollSync } from "../../lib/scroll/scroll-sync.js";
import RenderedBlock from "./RenderedBlock.svelte";

interface Props {
	rows: readonly SplitRow[];
	/** The side the whole file is missing from. */
	absentSide: "before" | "after" | null;
	/** Whether to say so here, which the first stretch of the document does. */
	saysAbsent: boolean;
	wordWrap: boolean;
	/** Pans every column of the document as one. */
	pansTogether: ReturnType<typeof createHorizontalScrollSync>;
	changes: RenderedChanges;
	onblockcontextmenu?: (event: MouseEvent, source: BlockSource) => void;
}

let {
	rows,
	absentSide,
	saysAbsent,
	wordWrap,
	pansTogether,
	changes,
	onblockcontextmenu,
}: Props = $props();

/** A jump goes to the side a reader reaches first. */
function jumpSide({ before }: SplitRow) {
	return before ? "before" : "after";
}
</script>

<div class="split-columns">
	{#each ["before", "after"] as const as side}
		{#if side === absentSide}
			<div
				class="split-column split-absent"
				style:grid-row="span {rows.length}"
			>
				{#if saysAbsent}
					Not present at this revision
				{/if}
			</div>
		{:else}
			<div
				class="split-column"
				style:grid-row="span {rows.length}"
				use:pansTogether
			>
				<div
					class="split-col-content min-w-full"
					data-prose-selection
					class:w-full={wordWrap}
					class:w-max={!wordWrap}
					style:grid-row="span {rows.length}"
				>
					{#each rows as row}
						{@const block = row[side]}
						<div
							class="split-cell"
							class:rendered-phantom={!block}
							data-side={side === "before" ? "left" : "right"}
						>
							{#if block}
								<RenderedBlock
									{block}
									change={jumpSide(row) === side ? row.change : null}
									{changes}
									oncontextmenu={onblockcontextmenu}
								/>
							{/if}
						</div>
					{/each}
				</div>
			</div>
		{/if}
	{/each}
</div>

<style>
/* Each column scrolls sideways by itself, and both take their rows from this
   grid, so a block stays level with its counterpart. */
.split-columns {
	display: grid;
	grid-template-columns: repeat(2, minmax(0, 1fr));
}
.split-column,
.split-col-content {
	display: grid;
	grid-template-rows: subgrid;
	grid-template-columns: minmax(0, 1fr);
}
.split-column {
	overflow-x: auto;
	overscroll-behavior-x: none;
	scrollbar-width: none;
	background: var(--color-bg);
}
.split-column:first-child {
	border-right: 1px solid var(--color-border);
}
/* Stretches the block over its whole row, so its tint fills it. */
.split-cell {
	display: grid;
}
.split-cell.rendered-phantom {
	background: var(--color-diff-phantom-bg);
}
/* Outside the rows, so the note cannot stretch the first of them. */
.split-absent {
	display: block;
	padding: var(--space-4);
	color: var(--color-text-muted);
	font-size: var(--text-body);
	font-style: italic;
}
</style>
