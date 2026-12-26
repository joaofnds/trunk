<script lang="ts">
import type { SplitRow } from "../../lib/diff/rendered-blocks.js";
import type { RenderedChanges } from "../../lib/diff/rendered-changes.svelte.js";
import type { BlockSource } from "../../lib/markdown.js";
import type { createHorizontalScrollSync } from "../../lib/scroll/scroll-sync.js";
import RenderedBlock from "./RenderedBlock.svelte";

interface Props {
	rows: readonly SplitRow[];
	absentSide: "before" | "after" | null;
	saysAbsent: boolean;
	wordWrap: boolean;
	pansTogether: ReturnType<typeof createHorizontalScrollSync>;
	changes: RenderedChanges;
	onblockcontextmenu: (event: MouseEvent, source: BlockSource) => void;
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

function jumpSide({ before }: SplitRow) {
	return before ? "before" : "after";
}

const COLUMN =
	"overflow-x-auto overscroll-x-none scrollbar-none bg-bg first:border-r first:border-border";
</script>

<div data-testid="rendered-columns" class="grid grid-cols-2">
	{#each ["before", "after"] as const as side}
		{#if side === absentSide}
			<!-- Outside the rows, so the note cannot stretch the first of them. -->
			<div
				data-testid="rendered-column"
				class={[COLUMN, "p-4 text-body leading-normal text-text-muted italic"]}
				style:grid-row="span {rows.length}"
			>
				{#if saysAbsent}
					Not present at this revision
				{/if}
			</div>
		{:else}
			<div
				data-testid="rendered-column"
				class={[COLUMN, "shares-rows"]}
				style:grid-row="span {rows.length}"
				use:pansTogether
			>
				<div
					class="shares-rows min-w-full"
					data-prose-selection
					class:w-full={wordWrap}
					class:w-max={!wordWrap}
					style:grid-row="span {rows.length}"
				>
					{#each rows as row}
						{@const block = row[side]}
						<div
							class="split-cell grid"
							class:rendered-phantom={!block}
							data-side={side === "before" ? "old" : "new"}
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
.shares-rows {
	display: grid;
	grid-template-rows: subgrid;
	grid-template-columns: minmax(0, 1fr);
}
.split-cell.rendered-phantom {
	background: var(--color-diff-phantom-bg);
}
</style>
