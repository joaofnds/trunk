<script lang="ts">
import type { Snippet } from "svelte";
import type { Channel } from "../../lib/command-replies.js";
import MessageAvatar from "./MessageAvatar.svelte";
import StatePill from "./StatePill.svelte";
import ThreadAuthor from "./ThreadAuthor.svelte";

interface Props {
	channel: Channel;
	createdAt: number;
	pending: boolean;
	actions: Snippet;
	children: Snippet;
}

const { channel, createdAt, pending, actions, children }: Props = $props();
</script>

<div
	data-testid="thread-message"
	class="thread-message grid gap-2 px-3 py-2"
	class:thread-message-agent={channel === "agent"}
>
	<MessageAvatar {channel} />
	<div class="flex min-w-0 flex-col">
		<div class="flex h-control-sm min-w-0 items-center gap-2">
			<ThreadAuthor {channel} {createdAt} />
			{#if pending}
				<StatePill state="pending" />
			{/if}
			<span class="flex-1"></span>
			<span data-testid="message-actions" class="-mr-2 flex items-center gap-2">
				{@render actions()}
			</span>
		</div>
		{@render children()}
	</div>
</div>

<style>
.thread-message {
	grid-template-columns: calc(5 * var(--u)) minmax(0, 1fr);
}
.thread-message-agent {
	background: color-mix(in oklch, var(--color-accent-alt) 6%, transparent);
}
</style>
