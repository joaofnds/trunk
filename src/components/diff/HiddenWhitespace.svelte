<script lang="ts">
import EyeOff from "@lucide/svelte/icons/eye-off";
import { hiddenWhitespace } from "../../lib/diff/hidden-whitespace.js";
import Banner from "../../lib/ui/Banner.svelte";
import Button from "../../lib/ui/Button.svelte";

interface Props {
	changes: number;
	onshow: () => void;
}

const { changes, onshow }: Props = $props();
</script>

<Banner tone="neutral" data-testid="hidden-whitespace">
	{#snippet icon()}
		<EyeOff aria-hidden="true" />
	{/snippet}
	<span class="min-w-0 flex-1 text-callout text-text"
		>{hiddenWhitespace(changes)}</span
	>
	<Button size="sm" aria-label="Show Whitespace Changes" onclick={onshow}
		>Show</Button
	>
</Banner>
