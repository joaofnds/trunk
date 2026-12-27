<script lang="ts">
import type { FileDiff } from "../../lib/command-replies.js";
import type { DiffThreads } from "../../lib/diff/diff-threads.js";
import { hiddenWhitespace } from "../../lib/diff/hidden-whitespace.js";
import { filterThreads } from "../../lib/review/review-filter.js";
import { threadsOnFile } from "../../lib/review/thread-location.js";
import Button from "../../lib/ui/Button.svelte";
import EmptyState from "../../lib/ui/EmptyState.svelte";
import InlineThread from "../review/InlineThread.svelte";

interface Props {
	/** The file, or null where the commit does not hold it. */
	file: FileDiff | null;
	onshowwhitespace: () => void;
	path: string | null;
	threads: DiffThreads;
	repoPath: string;
}

const { file, onshowwhitespace, path, threads, repoPath }: Props = $props();

const renamedFrom = $derived(file?.status === "Renamed" ? file.old_path : null);
const onFile = $derived(
	filterThreads(threadsOnFile(threads.all, path), threads.filter),
);
</script>

{#snippet showWhitespace()}
	<Button size="base" onclick={onshowwhitespace}
		>Show Whitespace Changes</Button
	>
{/snippet}

<div class="h-full grid content-center-safe overflow-y-auto" data-thread-scroll>
	{#if file && file.hidden_whitespace_changes > 0}
		<EmptyState title="Only whitespace changed" actions={showWhitespace}>
			<p class="wrap-anywhere">
				{#if renamedFrom}
					Renamed from {renamedFrom}.
				{/if}
				{hiddenWhitespace(file.hidden_whitespace_changes)}.
			</p>
		</EmptyState>
	{:else if renamedFrom}
		<EmptyState title="Renamed without changes">
			<p class="wrap-anywhere">This file's content matches {renamedFrom}.</p>
		</EmptyState>
	{:else}
		<EmptyState title="No changes to show">
			<p>This file has no diff here.</p>
		</EmptyState>
	{/if}
	{#if onFile.length > 0}
		<div class="flex flex-col gap-2 p-2">
			{#each onFile as thread (thread.id)}
				<InlineThread
					{thread}
					{repoPath}
					editor={threads.editorFor(thread)}
					folds={threads.folds}
					virtualized={false}
					split={false}
				/>
			{/each}
		</div>
	{/if}
</div>
