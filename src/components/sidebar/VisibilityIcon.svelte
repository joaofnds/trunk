<script lang="ts">
import Eye from "@lucide/svelte/icons/eye";
import EyeOff from "@lucide/svelte/icons/eye-off";

interface Props {
	hidden: boolean;
}

let { hidden }: Props = $props();
</script>

{#if hidden}
	<EyeOff size={12} />
{:else}
	<Eye size={12} />
{/if}
