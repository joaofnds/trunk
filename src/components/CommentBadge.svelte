<script lang="ts">
import MessageSquare from "@lucide/svelte/icons/message-square";
import {
	type ReviewTally,
	tallyEntries,
	tallyInWords,
	tallyTotal,
	threadToneColor,
} from "../lib/review/review-filter.js";

interface Props {
	tally: ReviewTally | null | undefined;
}

const { tally }: Props = $props();

const pills = $derived(tallyEntries(tally));
</script>

{#if tally && tallyTotal(tally) > 0}
	{@const label = tallyInWords(tally, "review comment")}
	<span
		data-testid="comment-badge"
		class="shrink-0 inline-flex items-center gap-1"
		role="img"
		aria-label={label}
		data-tooltip={label}
	>
		{#each pills as pill, index (pill.tone)}
			<span
				class="comment-badge-pill"
				data-testid="comment-badge-pill"
				style:--thread-tone={threadToneColor(pill.tone)}
				>{#if index === 0}
					<MessageSquare size={12} aria-hidden="true" />
				{/if}
				{pill.count}</span
			>
		{/each}
	</span>
{/if}

<style>
.comment-badge-pill {
	height: calc(4 * var(--u));
	padding: 0 var(--space-1);
	display: inline-flex;
	align-items: center;
	gap: var(--space-1);
	color: var(--thread-tone);
	border: 1px solid color-mix(in oklch, var(--thread-tone) 35%, transparent);
	border-radius: var(--radius-pill);
	font-size: var(--text-caption);
	font-weight: var(--weight-semibold);
	line-height: var(--leading-none);
}
</style>
