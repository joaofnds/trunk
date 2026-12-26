<script lang="ts">
import ChevronDown from "@lucide/svelte/icons/chevron-down";
import ChevronRight from "@lucide/svelte/icons/chevron-right";

interface Props {
	open: boolean;
}

const { open }: Props = $props();
</script>

{#if open}
	<ChevronDown size={12} aria-hidden="true" />
{:else}
	<ChevronRight size={12} aria-hidden="true" />
{/if}
