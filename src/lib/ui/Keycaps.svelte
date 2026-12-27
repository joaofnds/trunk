<script lang="ts">
import { keyName } from "../keyboard.js";

interface Props {
	keys: readonly string[];
}

const { keys }: Props = $props();
</script>

<span class="inline-flex items-center gap-1"
	>{#each keys as key (key)}
		<kbd
			class="inline-flex items-center justify-center h-control-xs px-1 rounded border border-border bg-surface-raised font-sans text-caption font-medium text-text-muted"
			><span>{keyName(key)}</span></kbd
		>
	{/each}</span
>
