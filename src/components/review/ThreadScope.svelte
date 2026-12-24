<script lang="ts">
// What a card under its file's header is about: lines, the whole file or, in a
// commit's own group, the whole commit.

import FileText from "@lucide/svelte/icons/file-text";
import GitCommitHorizontal from "@lucide/svelte/icons/git-commit-horizontal";
import type { Thread } from "../../lib/command-replies.js";
import { fullLocation, linesInWords } from "../../lib/review/thread-labels.js";
import { threadLocation } from "../../lib/review/thread-location.js";
import LinkButton from "../../lib/ui/LinkButton.svelte";

interface Props {
	thread: Thread;
	jumpable: boolean;
	onjump: ((thread: Thread) => void) | undefined;
}

let { thread, jumpable, onjump }: Props = $props();

const location = $derived(threadLocation(thread));
</script>

<span
	class="comment-card-scope inline-flex shrink-0 items-stretch self-stretch whitespace-nowrap text-small text-text-muted"
	title={location !== null && onjump ? fullLocation(location) : undefined}
	class:pointer-events-auto={location !== null && onjump !== undefined}
>
	{#if location !== null && onjump}
		<LinkButton
			tone="muted"
			disabled={!jumpable}
			onclick={() => onjump?.(thread)}
			>{@render scope()}</LinkButton
		>
	{:else}
		{@render scope()}
	{/if}
</span>

{#snippet scope()}
	<span
		class="inline-flex h-full items-center gap-1"
		class:font-mono={location !== null && !location.wholeFile}
	>
		{#if location === null}
			<GitCommitHorizontal size={12} aria-hidden="true" />Whole commit
		{:else}
			{#if location.wholeFile}
				<FileText size={12} aria-hidden="true" />
			{/if}
			{linesInWords(location)}
		{/if}
	</span>
{/snippet}
