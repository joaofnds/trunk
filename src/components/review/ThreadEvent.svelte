<script lang="ts">
import type { StateChange } from "../../lib/command-replies.js";
import { CHANGE_TEXT } from "../../lib/review/thread-timeline.js";
import Age from "../Age.svelte";
import ReviewCommitBadge from "./ReviewCommitBadge.svelte";
import StateGlyph from "./StateGlyph.svelte";

interface Props {
	change: StateChange;
}

const { change }: Props = $props();
</script>

<div
	class="flex h-control items-center gap-2 overflow-hidden whitespace-nowrap px-3 text-small text-text-muted"
>
	<span class="inline-flex w-control-sm shrink-0 justify-center">
		<StateGlyph state={change.state} />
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
	<span aria-hidden="true">·</span>
	<Age at={change.created_at} omitsAgo />
</div>
