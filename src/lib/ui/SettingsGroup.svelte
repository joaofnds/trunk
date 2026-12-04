<script lang="ts">
import type { Snippet } from "svelte";

interface Props {
	/** The caption over the group, which names it. */
	title?: string;
	children: Snippet;
}

let { title, children }: Props = $props();

const captionId = `settings-group-${crypto.randomUUID()}`;

const CAPTION = "px-1 text-callout font-semibold text-text-muted";
const WELL =
	"flex flex-col divide-y divide-border rounded border border-border bg-surface";
</script>

<!-- Settings rows on an inset well, ruled between rows, as macOS System
     Settings groups them. A fieldset is a group to assistive tech, named by its
     caption; it would keep its content's width, so it is let shrink. -->
<fieldset
	aria-labelledby={title ? captionId : undefined}
	class="flex min-w-0 flex-col gap-2"
>
	{#if title}
		<h4 id={captionId} class={CAPTION}>{title}</h4>
	{/if}
	<div class={WELL}>{@render children()}</div>
</fieldset>
