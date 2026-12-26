<script lang="ts">
import type { Snippet } from "svelte";

interface Props {
	children: Snippet;
}

const { children }: Props = $props();
</script>

<kbd
	class="inline-flex items-center justify-center h-control-xs px-1 rounded border border-border bg-surface-raised font-sans text-caption font-medium text-text-muted"
	>{@render children()}</kbd
>
