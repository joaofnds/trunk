<script lang="ts">
import type { Snippet } from "svelte";

let { label, children }: { label: string; children: Snippet } = $props();
</script>

<fieldset
	class="inline-flex min-w-0 shrink-0 items-center gap-1 whitespace-nowrap"
	aria-label="{label} actions"
>
	<span class="px-1 text-small font-medium text-text-muted">{label}</span>
	{@render children()}
</fieldset>
