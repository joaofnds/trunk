<script lang="ts">
import type { AttachedRange, DiffRow } from "../../lib/diff/diff-rows.js";
import type { DiffThreads } from "../../lib/diff/diff-threads.js";
import type { RangeAttachment } from "../review/ThreadCard.svelte";
import InlineThread from "./InlineThread.svelte";

interface Props {
	item: Extract<DiffRow, { kind: "comment" }>;
	repoPath: string;
	threads: DiffThreads;
	activeRangeThreadId: string | null;
	split: boolean;
}

let { item, repoPath, threads, activeRangeThreadId, split }: Props = $props();

const others = $derived(
	item.threads.filter((thread) => !item.attachedRanges?.has(thread.id)),
);

function attachmentOf({ thread, overlaps }: AttachedRange): RangeAttachment {
	if (thread.id === activeRangeThreadId) return "active-edge";

	return overlaps ? "border" : "edge";
}
</script>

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
		<InlineThread
			virtualized
			thread={range.thread}
			{attachment}
			{split}
			{repoPath}
			{threads}
		/>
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
			<InlineThread virtualized {thread} {split} {repoPath} {threads} />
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
