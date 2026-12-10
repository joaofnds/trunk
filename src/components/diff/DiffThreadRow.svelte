<script lang="ts">
import type { DiffRow } from "../../lib/diff-rows.js";
import type { ThreadEditorSession } from "../../lib/review-editors.svelte.js";
import type { ThreadFolds } from "../../lib/thread-folds.svelte.js";
import type { Thread } from "../../lib/types.js";
import InlineThread from "./InlineThread.svelte";

interface Props {
	item: Extract<DiffRow, { kind: "comment" | "thread-header" }>;
	repoPath: string;
	folds: ThreadFolds;
	editorSessionForThread?: (thread: Thread) => ThreadEditorSession;
	onjumpstart: (id: string) => void;
}

let { item, repoPath, folds, editorSessionForThread, onjumpstart }: Props =
	$props();
</script>

{#if item.kind === "thread-header"}
	<InlineThread
		virtualized
		part="header"
		thread={item.thread}
		{repoPath}
		{folds}
	/>
{:else}
	{@const range = item.threads.find(
		(thread) => thread.id === item.rangeThreadId,
	)}
	{@const others = item.threads.filter(
		(thread) => thread.id !== item.rangeThreadId,
	)}
	{#if range}
		{#key range.id}
			<InlineThread
				virtualized
				thread={range}
				{repoPath}
				{folds}
				{editorSessionForThread}
				part="body"
				onjumpstart={() => onjumpstart(range.id)}
			/>
		{/key}
	{/if}
	{#if others.length > 0}
		<div class="thread-row" class:after-range={range !== undefined}>
			{#each others as thread (thread.id)}
				<InlineThread
					virtualized
					{thread}
					{repoPath}
					{folds}
					{editorSessionForThread}
				/>
			{/each}
		</div>
	{/if}
{/if}

<style>
.thread-row {
	display: flex;
	flex-direction: column;
	gap: var(--space-2);
}
.after-range {
	padding: var(--space-2) var(--space-2) var(--space-2) var(--space-3);
}
</style>
