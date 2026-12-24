<script lang="ts">
// One move of a thread's state, set between the replies it came between: who
// moved it, to what, the commit the agent named as its fix, and how long ago.

import type { StateChange } from "../../lib/command-replies.js";
import { getMinuteClock } from "../../lib/minute-clock.svelte.js";
import { compactLabel, exactLabel } from "../../lib/relative-time.js";
import { CHANGE_TEXT } from "../../lib/review/thread-timeline.js";
import ReviewCommitBadge from "./ReviewCommitBadge.svelte";
import StateGlyph from "./StateGlyph.svelte";

interface Props {
	change: StateChange;
}

let { change }: Props = $props();

const clock = getMinuteClock();
</script>

<div
	class="flex h-control items-center gap-2 overflow-hidden whitespace-nowrap px-3 text-small text-text-muted"
>
	<span class="inline-flex w-control-sm shrink-0 justify-center">
		<StateGlyph state={change.state} size={12} />
	</span>
	{#if change.channel === "agent"}
		<span class="font-semibold text-accent-alt">Agent</span>
	{:else}
		<span class="font-semibold text-text">You</span>
	{/if}
	<span>{CHANGE_TEXT[change.state]}</span>
	{#if change.commit}
		<span>in</span>
		<ReviewCommitBadge hash={change.commit} />
	{/if}
	<time
		class="shrink-0 font-mono text-caption text-text-subtle"
		title={exactLabel(change.created_at)}
		>· {compactLabel(change.created_at, { nowMinute: clock.minute })}</time
	>
</div>
