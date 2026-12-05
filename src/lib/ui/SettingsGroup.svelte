<script lang="ts">
import type { Snippet } from "svelte";

interface Props {
	/** The heading over the group, which names it. */
	title?: string;
	children: Snippet;
}

let { title, children }: Props = $props();

const headingId = `settings-group-${crypto.randomUUID()}`;

const HEADING = "px-1 text-body font-semibold text-text-strong";
const WELL =
	"flex flex-col divide-y divide-border rounded border border-border bg-surface-group px-3";
</script>

<!-- Settings rows on a group raised a step above the surface around it, ruled
     between rows, as macOS System Settings groups them. The rows stand in from
     the group's edges, so a rule stops where their text does. A fieldset is a
     group to assistive tech, named by its heading; it would keep its content's
     width, so it is let shrink. -->
<fieldset
	aria-labelledby={title ? headingId : undefined}
	class="flex min-w-0 flex-col gap-2"
>
	{#if title}
		<h4 id={headingId} class={HEADING}>{title}</h4>
	{/if}
	<div class={WELL}>{@render children()}</div>
</fieldset>
