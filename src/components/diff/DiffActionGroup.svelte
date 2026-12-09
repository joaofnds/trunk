<script lang="ts">
import type { Snippet } from "svelte";

let { label, children }: { label: string; children: Snippet } = $props();
</script>

<fieldset
	class="inline-flex min-w-0 shrink-0 items-center gap-1 rounded bg-surface-raised px-1 ring-1 ring-inset ring-border whitespace-nowrap"
	aria-label="{label} actions"
>
	<span class="text-small font-semibold text-text">{label}</span>
	{@render children()}
</fieldset>
