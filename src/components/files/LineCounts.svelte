<script lang="ts">
import type { LineCount } from "../../lib/files/line-counts.js";

interface Props {
	lines: LineCount;
}

const { lines }: Props = $props();
</script>

{#if lines.insertions > 0 || lines.deletions > 0}
	<span
		data-testid="line-counts"
		class="inline-flex shrink-0 gap-x-2 font-mono text-caption"
	>
		{#if lines.insertions > 0}
			<span class="text-diff-add">+{lines.insertions}</span>
		{/if}
		{#if lines.deletions > 0}
			<span class="text-diff-delete">−{lines.deletions}</span>
		{/if}
	</span>
{/if}
