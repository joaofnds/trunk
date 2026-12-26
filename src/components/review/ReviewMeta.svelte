<script lang="ts">
import type { Snippet } from "svelte";
import { exactDate } from "../../lib/exact-date.js";

interface Props {
	readonly date?: number;
	readonly children: Snippet;
}

const { date, children }: Props = $props();
</script>

<span
	class="font-mono text-caption whitespace-nowrap text-text-subtle"
	{...date === undefined ? {} : exactDate(date)}
	>{@render children()}</span
>
