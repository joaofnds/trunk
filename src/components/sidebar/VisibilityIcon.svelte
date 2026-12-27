<script lang="ts">
import Eye from "@lucide/svelte/icons/eye";
import EyeOff from "@lucide/svelte/icons/eye-off";
import { CONTROL_GLYPH } from "../../lib/ui/glyph-sizes.js";

interface Props {
	hidden: boolean;
}

const { hidden }: Props = $props();
</script>

{#if hidden}
	<EyeOff size={CONTROL_GLYPH} />
{:else}
	<Eye size={CONTROL_GLYPH} />
{/if}
