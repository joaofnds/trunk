<script lang="ts">
import type { Thread } from "../../lib/command-replies.js";
import { lineSuffix, splitPath } from "../../lib/review/thread-labels.js";
import type { ThreadLocation } from "../../lib/review/thread-location.js";
import LinkButton from "../../lib/ui/LinkButton.svelte";

interface Props {
	thread: Thread;
	location: ThreadLocation;
	dimmed: boolean;
	jumpable: boolean;
	onjump: ((thread: Thread) => void) | undefined;
}

let { thread, location, dimmed, jumpable, onjump }: Props = $props();

const path = $derived(splitPath(location.path));
</script>

<span
	class="comment-card-fileref min-w-0 truncate font-mono text-small"
	class:comment-card-fileref-dim={dimmed}
	class:pointer-events-auto={jumpable && onjump}
>
	{#if jumpable && onjump}
		<LinkButton aria-label="Jump to code" onclick={() => onjump?.(thread)}
			>{@render reference()}</LinkButton
		>
	{:else}
		{@render reference()}
	{/if}
</span>

{#snippet reference()}
	<span class="fileref-dir">{path.directory}</span
	><span class="fileref-name">{path.name}</span
	><span class="fileref-range">{lineSuffix(location)}</span>
{/snippet}

<style>
.fileref-dir {
	color: var(--color-text-muted);
}
.fileref-name {
	color: var(--color-text-strong);
	font-weight: var(--weight-medium);
}
.fileref-range {
	color: var(--color-accent);
}
/* A solid dim color, since opacity on the text would blend it toward the card
   and drop it below AAA. */
.comment-card-fileref-dim .fileref-dir,
.comment-card-fileref-dim .fileref-name,
.comment-card-fileref-dim .fileref-range {
	color: var(--color-text-subtle);
}
</style>
