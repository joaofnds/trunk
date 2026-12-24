<script lang="ts">
import type { FileDiff } from "../../lib/command-replies.js";
import type { DiffThreads } from "../../lib/diff/diff-threads.js";
import { filterThreads } from "../../lib/review/review-filter.js";
import { threadsOnFile } from "../../lib/review/thread-location.js";
import Button from "../../lib/ui/Button.svelte";
import ReviewEmpty from "../review/ReviewEmpty.svelte";
import InlineThread from "./InlineThread.svelte";

interface Props {
	/** The file, or undefined where the commit does not hold it. */
	file: FileDiff | undefined;
	ignoreWhitespace: boolean;
	onshowwhitespace: () => void;
	path: string | null;
	threads: DiffThreads;
	repoPath: string;
}

let {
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
		>Show whitespace changes</Button
	>
{/snippet}

<div class="h-full grid content-center-safe overflow-y-auto" data-thread-scroll>
	<!-- Without this, a rename with nothing in its content to show reads as a
	     diff that failed to load. A path has no spaces to wrap at, so the line
	     may break anywhere rather than run out of the box. -->
	{#if file?.status === "Renamed" && file.old_path}
		<ReviewEmpty
			title="Renamed without changes"
			actions={ignoreWhitespace ? showWhitespace : undefined}
		>
			<p class="wrap-anywhere">
				This file's content matches
				{file.old_path}{ignoreWhitespace ? " once whitespace is ignored" : ""}.
			</p>
		</ReviewEmpty>
	{:else if file && ignoreWhitespace}
		<ReviewEmpty title="No changes to show" actions={showWhitespace}>
			<p>Nothing is left to show with whitespace ignored.</p>
		</ReviewEmpty>
	{:else}
		<ReviewEmpty title="No changes to show">
			<p>This file has no diff here.</p>
		</ReviewEmpty>
	{/if}
	{#if onFile.length > 0}
		<div class="flex flex-col gap-2 p-2">
			{#each onFile as thread (thread.id)}
				<InlineThread {thread} {repoPath} {threads} />
			{/each}
		</div>
	{/if}
</div>
