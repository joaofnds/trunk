<script lang="ts">
import MessageSquare from "@lucide/svelte/icons/message-square";
import { plural } from "../lib/plural.js";
import {
	type ReviewTally,
	tallyBreakdown,
	tallyEntries,
	tallyTotal,
	threadToneColor,
} from "../lib/review/review-filter.js";

interface Props {
	tally: ReviewTally | null | undefined;
}

let { tally }: Props = $props();

const count = $derived(tallyTotal(tally));
const pills = $derived(tallyEntries(tally));

const label = $derived.by(() => {
	const total = plural(count, "review comment");
	const breakdown = tallyBreakdown(pills);
	return breakdown ? `${total}, ${breakdown}` : total;
});
</script>

{#if count > 0}
	<span class="comment-badge" role="img" aria-label={label}>
		{#each pills as pill, index (pill.tone)}
			<span
				class="comment-badge-pill"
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
.comment-badge {
	flex-shrink: 0;
	display: inline-flex;
	align-items: center;
	gap: var(--space-1);
}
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
