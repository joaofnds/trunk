<script lang="ts">
import {
	parseSummary,
	prefixToneVar,
} from "../../lib/staging/commit-prefix.js";

interface Props {
	summary: string;
}

let { summary }: Props = $props();

const parsed = $derived(parseSummary(summary));
</script>

{#if parsed.prefix}
	<span style:color={prefixToneVar(parsed.prefix)}
		>{parsed.prefix}{parsed.scope}{parsed.bang}</span
	><span class="prefix-colon">{": "}</span>{parsed.rest}
{:else}
	{summary}
{/if}

<style>
.prefix-colon {
	color: var(--color-text-muted);
}
</style>
