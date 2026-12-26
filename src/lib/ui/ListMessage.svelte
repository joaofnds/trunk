<script lang="ts">
import type { Snippet } from "svelte";

interface Props {
	id?: string;
	/** Without one it says nothing, and keeps its status region mounted, empty
	 *  and out of the layout, so the next sentence is read out as a change. */
	children: Snippet | undefined;
}

const { id, children }: Props = $props();

const LINE = "px-3 py-2 text-callout text-text-muted wrap-anywhere";
const SILENT = "sr-only";
</script>

<div {id} role="status" class={children ? LINE : SILENT}
	>{#if children}
		{@render children()}
	{/if}</div
>
