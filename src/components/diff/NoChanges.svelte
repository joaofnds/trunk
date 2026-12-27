<script lang="ts">
import type { FileDiff } from "../../lib/command-replies.js";
import type { DiffThreads } from "../../lib/diff/diff-threads.js";
import { filterThreads } from "../../lib/review/review-filter.js";
import { threadsOnFile } from "../../lib/review/thread-location.js";
import Button from "../../lib/ui/Button.svelte";
import EmptyState from "../../lib/ui/EmptyState.svelte";
import InlineThread from "../review/InlineThread.svelte";

interface Props {
	/** The file, or null where the commit does not hold it. */
	file: FileDiff | null;
	ignoreWhitespace: boolean;
	onshowwhitespace: () => void;
	path: string | null;
	threads: DiffThreads;
	repoPath: string;
}

const {
	file,
	ignoreWhitespace,
	onshowwhitespace,
	path,
	threads,
	repoPath,
}: Props = $props();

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
	{#if file?.status === "Renamed" && file.old_path}
		<EmptyState
			title="Renamed without changes"
			actions={ignoreWhitespace ? showWhitespace : undefined}
		>
			<p class="wrap-anywhere">
				This file's content matches
				{file.old_path}{ignoreWhitespace ? " once whitespace is ignored" : ""}.
			</p>
		</EmptyState>
	{:else if file && ignoreWhitespace}
		<EmptyState title="No changes to show" actions={showWhitespace}>
			<p>Nothing is left to show with whitespace ignored.</p>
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
