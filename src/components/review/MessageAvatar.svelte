<script lang="ts">
import User from "@lucide/svelte/icons/user";
import type { Channel } from "../../lib/command-replies.js";
import { reviewer } from "../../lib/review/reviewer.svelte.js";

interface Props {
	channel: Channel;
	size?: "md" | "sm";
}

const { channel, size = "md" }: Props = $props();

const BOX =
	"message-avatar inline-flex shrink-0 items-center justify-center select-none";
const SIZES = { md: "size-5", sm: "size-4" };

const me = reviewer();
</script>

{#if channel === "agent"}
	<span
		class={[
			BOX,
			SIZES[size],
			"message-avatar-agent rounded font-mono text-caption leading-none font-semibold",
		]}
		data-tooltip="Agent (via trunk CLI)"
		>&gt;_</span
	>
{:else}
	<span
		class={[BOX, SIZES[size], "rounded-full bg-surface-chip text-text"]}
		data-tooltip="You"
		>{#if me?.initials}
			<span class="font-sans text-caption leading-none font-semibold"
				>{me.initials}</span
			>
		{:else}
			<User size={size === "md" ? 12 : 10} aria-hidden="true" />
		{/if}</span
	>
{/if}

<style>
.message-avatar {
	box-shadow: inset 0 0 0 1px var(--color-border-strong);
}
.message-avatar-agent {
	color: var(--color-accent-alt);
	background: color-mix(
		in oklch,
		var(--color-accent-alt) 20%,
		var(--color-surface-raised)
	);
	box-shadow: inset 0 0 0 1px
		color-mix(in oklch, var(--color-accent-alt) 45%, transparent);
}
</style>
