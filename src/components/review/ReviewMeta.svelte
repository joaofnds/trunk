<script lang="ts">
import type { Snippet } from "svelte";

const { title, children }: { title?: string; children: Snippet } = $props();
</script>

<!-- A count or a time at the end of one of the review's bars. -->
<span class="review-meta" {title}>{@render children()}</span>

<style>
.review-meta {
	font-family: var(--font-mono);
	font-size: var(--text-caption);
	color: var(--color-text-subtle);
	white-space: nowrap;
}
</style>
