<script lang="ts">
// What a card's header says of the conversation: its first words while folded,
// then its latest state change, so a folded card still says whether the agent
// claimed it, or how many replies it holds.

import type { Thread } from "../../lib/command-replies.js";
import { getMinuteClock } from "../../lib/minute-clock.svelte.js";
import { compactLabel } from "../../lib/relative-time.js";
import { CHANGE_TEXT } from "../../lib/review/thread-timeline.js";

interface Props {
	thread: Thread;
	collapsed: boolean;
}

let { thread, collapsed }: Props = $props();

const clock = getMinuteClock();

const firstWords = $derived(
	thread.text
		.replace(/```[\s\S]*?```/g, "")
		.replace(/[`*]/g, "")
		.replace(/\s+/g, " ")
		.trim(),
);
const lastChange = $derived(thread.history.at(-1));
const replies = $derived(thread.replies.length);
</script>

{#if collapsed}
	<span
		class="min-w-0 flex-1 truncate text-callout text-text-subtle"
		class:line-through={thread.state === "dismissed"}
		>{firstWords}</span
	>
{:else}
	<span class="flex-1"></span>
{/if}
{#if lastChange}
	<span class="shrink-0 whitespace-nowrap text-small text-text-subtle"
		><span
			class="font-semibold"
			class:text-accent-alt={lastChange.channel === "agent"}
			class:text-text-muted={lastChange.channel === "human"}
			>{lastChange.channel === "agent" ? "Agent" : "You"}</span
		>
		{CHANGE_TEXT[lastChange.state]}
		·
		{compactLabel(lastChange.created_at, { nowMinute: clock.minute })}</span
	>
{:else if collapsed && replies > 0}
	<span class="shrink-0 whitespace-nowrap text-small text-text-subtle"
		>{replies}
		{replies === 1 ? "reply" : "replies"}</span
	>
{/if}
