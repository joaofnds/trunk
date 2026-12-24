<script lang="ts">
// The keys that act on a Mac's folders, below the picker's list.
import Keycap from "../../lib/ui/Keycap.svelte";

let {
	keys,
}: {
	/** The keys pressed together, and what they do. */
	keys: readonly [readonly string[], string][];
} = $props();
</script>

<p
	role="note"
	aria-label="Keyboard shortcuts"
	class="flex flex-wrap items-center gap-x-3 gap-y-1 min-h-bar px-4 py-1 m-0 shrink-0 border-t border-border text-small text-text-subtle"
>
	{#each keys as [pressed, meaning] (pressed.join(""))}
		<span class="inline-flex items-center gap-1 whitespace-nowrap">
			{#each pressed as key (key)}
				<Keycap>{key}</Keycap>
			{/each}
			{meaning}
		</span>
	{/each}
</p>
