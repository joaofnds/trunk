<script lang="ts">
import Keycaps from "../../lib/ui/Keycaps.svelte";

const {
	keys,
}: {
	keys: readonly [readonly string[], string][];
} = $props();
</script>

<p
	role="note"
	aria-label="Keyboard shortcuts"
	class="flex flex-wrap items-center gap-x-3 gap-y-1 min-h-bar px-4 py-1 shrink-0 shadow-hairline-top text-small text-text-subtle"
>
	{#each keys as [pressed, meaning] (pressed.join(""))}
		<span class="inline-flex items-center gap-1 whitespace-nowrap">
			<Keycaps keys={pressed} />
			{meaning}
		</span>
	{/each}
</p>
