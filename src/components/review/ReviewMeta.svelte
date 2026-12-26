<script lang="ts">
import type { Snippet } from "svelte";
import { exactDate } from "../../lib/exact-date.js";

interface Props {
	readonly date?: number;
	readonly children: Snippet;
}

const { date, children }: Props = $props();
</script>

<span class="review-meta" {...date === undefined ? {} : exactDate(date)}
	>{@render children()}</span
>

<style>
.review-meta {
	font-family: var(--font-mono);
	font-size: var(--text-caption);
	color: var(--color-text-subtle);
	white-space: nowrap;
}
</style>
