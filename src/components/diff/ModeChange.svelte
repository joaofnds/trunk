<script lang="ts">
import FileTerminal from "@lucide/svelte/icons/file-terminal";
import Banner from "../../lib/ui/Banner.svelte";

interface Props {
	words: string;
}

const { words }: Props = $props();
</script>

<Banner tone="neutral" data-testid="mode-change">
	{#snippet icon()}
		<FileTerminal aria-hidden="true" />
	{/snippet}
	<span class="min-w-0 flex-1 text-callout text-text">{words}</span>
</Banner>
