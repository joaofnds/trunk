<script lang="ts">
import type { NamedShortcut } from "../keyboard.js";
import Keycaps from "./Keycaps.svelte";

const { shortcuts }: { shortcuts: readonly NamedShortcut[] } = $props();
</script>

<ul
	aria-label="Keyboard shortcuts"
	class="flex flex-wrap items-center gap-x-3 gap-y-1 text-small text-text-muted"
>
	{#each shortcuts as { keys, action } (keys.join(""))}
		<li class="inline-flex items-center gap-1 whitespace-nowrap">
			<Keycaps {keys} />
			<span>{action}</span>
		</li>
	{/each}
</ul>
