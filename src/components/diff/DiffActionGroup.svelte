<script lang="ts">
import type { Snippet } from "svelte";

let {
	label,
	children,
	header = false,
}: { label: string; children: Snippet; header?: boolean } = $props();
</script>

<fieldset
	class={[
		"inline-flex min-w-0 shrink-0 items-center gap-1 whitespace-nowrap",
		header && "header relative isolate ps-2 pe-1",
	]}
	aria-label="{label} actions"
>
	<span
		class={[
			"text-small font-medium",
			header ? "text-text" : "px-1 text-text-muted",
		]}
		>{label}</span
	>
	{@render children()}
</fieldset>

<style>
.header::before {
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
