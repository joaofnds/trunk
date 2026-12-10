<script lang="ts">
import type { DiffRow } from "../../lib/diff-rows.js";
import type { ThreadEditorSession } from "../../lib/review-editors.svelte.js";
import type { ThreadFolds } from "../../lib/thread-folds.svelte.js";
import type { Thread } from "../../lib/types.js";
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
	<div
		class="range-card"
		data-range-side={split ? range.side : undefined}
		data-range-rail={!range.overlaps || active ? "" : undefined}
		data-range-active={active ? "" : undefined}
	>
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
