<script lang="ts">
import {
	parseSummary,
	prefixToneVar,
} from "../../lib/staging/commit-prefix.js";

interface Props {
	summary: string;
}

const { summary }: Props = $props();

const parsed = $derived(parseSummary(summary));
</script>

{#if parsed.prefix}
	<span style:color={prefixToneVar(parsed.prefix)}
		>{parsed.prefix}{parsed.scope}{parsed.bang}</span
	><span class="text-text-muted">{": "}</span>{parsed.rest}
{:else}
	{summary}
{/if}
