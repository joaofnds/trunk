<script lang="ts">
import type { Thread } from "../../lib/command-replies.js";
import type { DiffRow } from "../../lib/diff/diff-rows.js";
import type { ThreadEditorSession } from "../../lib/review/review-editors.svelte.js";
import type { ThreadFolds } from "../../lib/review/thread-folds.svelte.js";
import InlineThread from "./InlineThread.svelte";

interface Props {
	item: Extract<DiffRow, { kind: "comment" }>;
	repoPath: string;
	folds: ThreadFolds;
	editorSessionForThread?: (thread: Thread) => ThreadEditorSession;
	activeRangeThreadId: string | null;
	split?: boolean;
}

let {
	item,
	repoPath,
	folds,
	editorSessionForThread,
	activeRangeThreadId,
	split = false,
}: Props = $props();

const others = $derived(
	item.threads.filter((thread) => !item.attachedRanges?.has(thread.id)),
);
</script>

{#each item.attachedRanges?.values() ?? [] as range (range.thread.id)}
	{@const active = range.thread.id === activeRangeThreadId}
	{@const railed = !range.overlaps || active}
	<div
		class="range-card"
		data-range-side={split ? range.side : undefined}
		data-range-rail={railed ? "" : undefined}
		data-range-active={active ? "" : undefined}
	>
		{#if railed}
			<span class="range-rail" aria-hidden="true"></span>
		{/if}
		<InlineThread
			virtualized
			thread={range.thread}
			rangeAttached
			{split}
			{repoPath}
			{folds}
			{editorSessionForThread}
		/>
	</div>
{/each}
{#if others.length > 0}
	<div class="thread-row" class:after-range={item.attachedRanges !== undefined}>
		{#each others as thread (thread.id)}
			<InlineThread
				virtualized
				{thread}
				{split}
				{repoPath}
				{folds}
				{editorSessionForThread}
			/>
		{/each}
	</div>
{/if}

<style>
.range-card {
	padding: 0 var(--space-2) var(--space-2);
	/* Past the blame column, where one shows, so the card's rail goes on down
	   from the range's edge. Both sides share one inset in the inline layout. */
	padding-inline-start: calc(var(--space-2) + var(--blame-inset-new));
}
.range-card:where([data-range-side="Old"]) {
	padding-inline-start: calc(var(--space-2) + var(--blame-inset-old));
}
/* The range's edge goes on down beside the card as a stroke of its own, which
   the diff list draws as it draws the edge over the code rows. A border on the
   card would meet the card's top border in a diagonal corner join and notch
   the stroke. */
.range-card[data-range-rail] {
	display: grid;
	grid-template-columns: auto minmax(0, 1fr);
}
.range-card[data-range-rail] :global([data-range-card]) {
	border-inline-start-width: 0;
	border-end-start-radius: 0;
}
.thread-row {
	display: flex;
	flex-direction: column;
	gap: var(--space-2);
}
.after-range {
	padding: var(--space-2) var(--space-2) var(--space-2) var(--space-3);
}
</style>
