<script lang="ts">
import EyeOff from "@lucide/svelte/icons/eye-off";
import { hiddenWhitespace } from "../../lib/diff/hidden-whitespace.js";

interface Props {
	changes: number;
}

const { changes }: Props = $props();
</script>

{#if changes > 0}
	{@const label = hiddenWhitespace(changes)}
	<span
		role="img"
		aria-label={label}
		data-tooltip={label}
		class="inline-flex shrink-0 text-text-muted"
	>
		<EyeOff size={14} aria-hidden="true" />
	</span>
{/if}
