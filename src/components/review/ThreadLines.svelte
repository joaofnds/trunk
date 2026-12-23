<script lang="ts">
// Where a card inside the diff sits. The diff already names the file, so the
// card names its lines and the review it belongs to.

import type { Thread } from "../../lib/command-replies.js";
import { diffLabel, fullLocation } from "../../lib/review/thread-labels.js";
import { threadLocation } from "../../lib/review/thread-location.js";

interface Props {
	thread: Thread;
	split: boolean;
}

let { thread, split }: Props = $props();

const location = $derived(threadLocation(thread));
</script>

{#if location !== null}
	<span
		class="comment-card-range pointer-events-auto"
		title={fullLocation(location)}
		>{diffLabel(thread, { split })}</span
	>
{/if}
<span
	class="pointer-events-auto shrink-0 font-mono text-small text-text-subtle"
	title="Review {thread.review_id}"
	>{thread.review_id}</span
>

<style>
.comment-card-range {
	flex-shrink: 0;
	color: var(--color-text);
	font-family: var(--font-mono);
	font-size: var(--text-small);
	line-height: var(--text-small--line-height);
	font-weight: var(--weight-medium);
}
</style>
