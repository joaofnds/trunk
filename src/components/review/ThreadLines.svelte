<script lang="ts">
import type { Thread } from "../../lib/command-replies.js";
import { diffLabel, fullLocation } from "../../lib/review/thread-labels.js";
import { threadLocation } from "../../lib/review/thread-location.js";

interface Props {
	thread: Thread;
	split: boolean;
}

const { thread, split }: Props = $props();

const location = $derived(threadLocation(thread));
</script>

{#if location !== null}
	<span
		data-testid="thread-lines"
		class="pointer-events-auto shrink-0 font-mono text-small font-medium text-text"
		data-tooltip={fullLocation(location)}
		>{diffLabel(thread, { split })}</span
	>
{/if}
<span
	class="pointer-events-auto shrink-0 font-mono text-small text-text-subtle"
	data-tooltip="Review {thread.review_id}"
	>{thread.review_id}</span
>
