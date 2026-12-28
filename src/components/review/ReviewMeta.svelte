<script lang="ts">
import type { Snippet } from "svelte";

interface Props {
	readonly children: Snippet;
}

const { children }: Props = $props();
</script>

<span class="text-small whitespace-nowrap tabular-nums text-text-subtle"
	>{@render children()}</span
>
