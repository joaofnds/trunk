<script lang="ts">
import { titleRuns } from "../../lib/review/review-title.js";

interface Props {
	title: string;
}

const { title }: Props = $props();
</script>

{#each titleRuns(title) as run, index (index)}
	{#if run.whole}
		<span class="whitespace-nowrap">{run.text}</span>
	{:else}
		{run.text}
	{/if}
{/each}
