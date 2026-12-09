<script lang="ts">
import type { Snippet } from "svelte";

let { label, children }: { label: string; children: Snippet } = $props();
</script>

<fieldset
	class="action-group inline-flex min-w-0 shrink-0 items-center whitespace-nowrap rounded border border-border bg-surface-raised"
	aria-label="{label} actions"
>
	<span class="px-1 text-small font-semibold text-text">{label}</span>
	{@render children()}
</fieldset>

<style>
.action-group {
	gap: calc(var(--space-1) / 2);
	padding-inline: calc(var(--space-1) / 2);
}
</style>
