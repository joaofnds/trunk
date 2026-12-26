<script lang="ts">
import type { Channel } from "../../lib/command-replies.js";
import { exactDate } from "../../lib/exact-date.js";
import { getMinuteClock } from "../../lib/minute-clock.svelte.js";
import { compactLabel } from "../../lib/relative-time.js";

interface Props {
	channel: Channel;
	createdAt: number;
}

const { channel, createdAt }: Props = $props();

const clock = getMinuteClock();
</script>

<span class="flex min-w-0 items-baseline gap-2">
	{#if channel === "agent"}
		<span class="text-callout font-semibold text-accent-alt">Agent</span>
		<span class="font-mono text-caption text-text-subtle">via trunk CLI</span>
	{:else}
		<span class="text-callout font-semibold text-text-strong">You</span>
	{/if}
	<time
		class="font-mono text-caption text-text-subtle"
		{...exactDate(createdAt)}
		>{compactLabel(createdAt, { nowMinute: clock.minute })}</time
	>
</span>
