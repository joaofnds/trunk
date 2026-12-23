<script lang="ts">
import { fromAction } from "svelte/attachments";
import { plural } from "../../lib/plural.js";
import type { ShownThreads } from "../../lib/review/shown-threads.svelte.js";
import { tooltip } from "../../lib/tooltip.js";
import LinkButton from "../../lib/ui/LinkButton.svelte";
import StateGlyph from "./StateGlyph.svelte";
import { THREAD_LABELS } from "./StatePill.svelte";

const { threads }: { threads: ShownThreads } = $props();

const STATES = [
	{ state: "open", tone: "text-thread-open" },
	{ state: "addressed", tone: "text-thread-addressed" },
	{ state: "done", tone: "text-thread-done" },
	{ state: "dismissed", tone: "text-thread-dismissed" },
	{ state: "stale", tone: "text-thread-stale" },
] as const;
</script>

<!-- How many threads are in each state, and the stale ones among them. Each
     count shows or hides its own. -->
<ul aria-label="Show threads by state" class="flex gap-3 list-none m-0 p-0">
	{#each STATES as { state, tone } (state)}
		{@const count = threads.countIn([state])}
		{@const on = threads.isStateShown(state)}
		{@const label = THREAD_LABELS[state]}
		{#if count > 0}
			<li class="inline-flex">
				<LinkButton
					tone="muted"
					aria-pressed={on}
					aria-label="{label} threads"
					onclick={() => threads.toggleState(state)}
					{@attach fromAction(
						tooltip,
						() =>
							`${label}: ${plural(count, "thread")}. Click to ${on ? "hide" : "show"}.`,
					)}
				>
					<span
						class="inline-flex items-center gap-1 font-mono"
						class:off={!on}
						class:text-text-disabled={!on}
					>
						<span class="inline-flex {tone}" aria-hidden="true">
							<StateGlyph {state} size={12} />
						</span>
						{count}
					</span>
				</LinkButton>
			</li>
		{/if}
	{/each}
</ul>

<style>
.off {
	outline: 1px dashed var(--color-border-strong);
	outline-offset: calc(3 * var(--u) / 4);
	border-radius: var(--radius);
}
</style>
