<script lang="ts">
import type { Channel } from "../../lib/command-replies.js";
import Age from "../Age.svelte";

interface Props {
	channel: Channel;
	createdAt: number;
}

const { channel, createdAt }: Props = $props();
</script>

<span class="flex min-w-0 items-baseline gap-2">
	{#if channel === "agent"}
		<span class="text-callout font-semibold text-accent-alt">Agent</span>
		<span class="text-small text-text-subtle">via trunk CLI</span>
	{:else}
		<span class="text-callout font-semibold text-text-strong">You</span>
	{/if}
	<Age at={createdAt} omitsAgo />
</span>
