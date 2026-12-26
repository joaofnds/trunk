<script module lang="ts">
import type { ReviewState, ThreadState } from "../../lib/command-replies.js";

type ThreadPill = ThreadState | "stale" | "orphaned" | "pending";

export const THREAD_LABELS: Record<ThreadState | "stale", string> = {
	open: "Open",
	addressed: "Addressed",
	done: "Done",
	dismissed: "Dismissed",
	stale: "Stale",
};

const LABELS: Record<Exclude<ThreadPill, "orphaned"> | ReviewState, string> = {
	...THREAD_LABELS,
	pending: "Pending",
	settled: "Settled",
};
</script>

<script lang="ts">
import { threadToneColor } from "../../lib/review/review-filter.js";
import StateGlyph from "./StateGlyph.svelte";

type Props =
	| { readonly state: Exclude<ThreadPill, "orphaned"> }
	| { readonly state: "orphaned"; readonly reason: string }
	| { readonly review: ReviewState };

const props: Props = $props();

const glyph = $derived("state" in props ? props.state : null);
const shown = $derived("state" in props ? props.state : props.review);

const label = $derived(
	"reason" in props
		? props.reason
		: LABELS["state" in props ? props.state : props.review],
);
const framed = $derived(
	glyph === null ||
		glyph === "orphaned" ||
		glyph === "pending" ||
		glyph === "stale",
);

const dashed = $derived(shown === "pending" || shown === "stale");

function toneOf(state: ThreadPill | ReviewState): string {
	switch (state) {
		case "settled":
			return threadToneColor("done");
		case "orphaned":
			return "var(--color-danger)";
		case "pending":
			return "var(--color-text-muted)";
		default:
			return threadToneColor(state);
	}
}

const PILL =
	"state-pill inline-flex items-center gap-1 shrink-0 h-control-xs text-caption font-medium font-sans whitespace-nowrap";
</script>

<span
	data-testid="state-pill"
	class={PILL}
	data-state={shown}
	style:--thread-tone={toneOf(shown)}
	class:pill-frame={framed}
	class:pill-dashed={dashed}
	class:rounded-full={framed}
	class:pr-2={framed}
	class:pl-1={framed && glyph !== null}
	class:pl-2={glyph === null}
>
	{#if glyph !== null}
		<StateGlyph state={glyph} size={12} />
	{/if}
	<span>{label}</span>
</span>

<style>
.state-pill {
	color: var(--thread-tone);
}
.pill-frame {
	background: color-mix(in oklch, var(--thread-tone) 12%, transparent);
	box-shadow: inset 0 0 0 1px
		color-mix(in oklch, var(--thread-tone) 30%, transparent);
}
.pill-frame.pill-dashed {
	background: transparent;
	box-shadow: none;
	border: 1px dashed color-mix(in oklch, var(--thread-tone) 70%, transparent);
}
</style>
