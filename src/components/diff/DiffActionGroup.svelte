<script lang="ts">
import type { Snippet } from "svelte";

const { label, children }: { label: string; children: Snippet } = $props();
</script>

<fieldset
	class="relative isolate inline-flex min-w-0 shrink-0 items-center gap-1 whitespace-nowrap ps-2 pe-1"
	aria-label="{label} actions"
>
	<span class="text-small font-medium text-text">{label}</span>
	{@render children()}
</fieldset>

<style>
fieldset::before {
	content: "";
	position: absolute;
	inset-block: calc((var(--control-base-h) - var(--control-sm-h)) / 2);
	inset-inline: 0;
	z-index: -1;
	pointer-events: none;
	border-radius: var(--radius);
	background: color-mix(
		in oklch,
		var(--color-hover) 42%,
		var(--color-selected-row)
	);
}
</style>
