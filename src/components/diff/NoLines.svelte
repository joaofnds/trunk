<script lang="ts">
import type { FileDiff } from "../../lib/command-replies.js";
import type { DiffThreads } from "../../lib/diff/diff-threads.js";
import { fileNotice } from "../../lib/diff/file-notice.js";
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

const notice = $derived(fileNotice(file));
const onFile = $derived(
	filterThreads(threadsOnFile(threads.all, path), threads.filter),
);
</script>

{#snippet showWhitespace()}
	<Button size="base" onclick={onshowwhitespace}
		>Show Whitespace Changes</Button
	>
{/snippet}

<div
	data-testid="file-notice"
	class="h-full grid content-center-safe overflow-y-auto"
	data-thread-scroll
>
	<EmptyState
		title={notice.title}
		actions={notice.hidesWhitespace ? showWhitespace : undefined}
	>
		<p class="wrap-anywhere">{notice.text}</p>
	</EmptyState>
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
