<script lang="ts">
import type { Thread } from "../../lib/command-replies.js";
import type { AttachedRange, DiffRow } from "../../lib/diff/diff-rows.js";
import type { DiffThreads } from "../../lib/diff/diff-threads.js";
import InlineThread, {
	type RangeAttachment,
} from "../review/InlineThread.svelte";

interface Props {
	item: Extract<DiffRow, { kind: "comment" }>;
	repoPath: string;
	threads: DiffThreads;
	activeRangeThreadId: string | null;
	split: boolean;
}

const { item, repoPath, threads, activeRangeThreadId, split }: Props = $props();

const others = $derived(
	item.threads.filter((thread) => !item.attachedRanges?.has(thread.id)),
);

function attachmentOf({ thread, overlaps }: AttachedRange): RangeAttachment {
	if (thread.id === activeRangeThreadId) return "active-edge";

	return overlaps ? "border" : "edge";
}
</script>

{#snippet card(thread: Thread, attachment?: RangeAttachment)}
	<InlineThread
		{thread}
		{repoPath}
		editor={threads.editorFor(thread)}
		folds={threads.folds}
		virtualized
		{split}
		{attachment}
	/>
{/snippet}

{#each item.attachedRanges?.values() ?? [] as range (range.thread.id)}
	{@const attachment = attachmentOf(range)}
	{@const railed = attachment !== "border"}
	<div
		data-testid="range-thread"
		class={["range-card", railed && "railed"]}
		data-range-side={range.side}
	>
		{#if railed}
			<span
				data-rail
				class={["rail", attachment === "active-edge" && "active"]}
				aria-hidden="true"
			></span>
		{/if}
		{@render card(range.thread, attachment)}
	</div>
{/each}
{#if others.length > 0}
	<div
		class={[
			"flex flex-col gap-2",
			item.attachedRanges !== undefined && "py-2 pr-2 pl-3",
		]}
	>
		{#each others as thread (thread.id)}
			{@render card(thread)}
		{/each}
	</div>
{/if}

<style>
.range-card {
	width: var(--range-card-width);
	padding: 0 var(--space-2) var(--space-2);
	padding-inline-start: calc(var(--space-2) + var(--blame-inset));
}
.range-card[data-range-side="New"] {
	margin-inline-start: var(--new-side-start);
}
.railed {
	display: grid;
	grid-template-columns: auto minmax(0, 1fr);
}
/* The edge over the range's code rows (ExactVirtualList.svelte) goes on down
   beside the card. */
.rail {
	box-sizing: content-box;
	width: 0;
	border: 1px solid var(--comment-range-edge);
	border-end-start-radius: var(--radius);
}
.rail.active {
	border-color: var(--comment-range-active);
}
</style>
