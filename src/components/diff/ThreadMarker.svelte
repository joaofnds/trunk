<script lang="ts">
// The threads starting on a diff line, counted in the state of the most urgent,
// in the column the row model reserves on every diff line. A line with none
// draws the empty column, so every row's code starts at the same place.
import { rangeOn } from "../../lib/comment-matching.js";
import type { LineMarker } from "../../lib/diff-rows.js";
import { threadToneColor } from "../../lib/review-filter.js";
import type { Thread } from "../../lib/types.js";
import Button from "../../lib/ui/Button.svelte";

interface Props {
	marker: LineMarker | null;
	width: string;
	rangeThreads?: ReadonlySet<string>;
	shownRangeThreads?: ReadonlySet<string>;
	onactivate?: (thread: Thread, keyboard: boolean) => void;
}

let { marker, width, rangeThreads, shownRangeThreads, onactivate }: Props =
	$props();
const choices = $derived(
	marker?.threads?.filter((thread) => rangeThreads?.has(thread.id)) ?? [],
);
const shown = $derived(
	choices.findIndex((thread) => shownRangeThreads?.has(thread.id)),
);
const next = $derived(choices[(shown + 1) % choices.length]);
const range = $derived(next && (rangeOn(next, "New") ?? rangeOn(next, "Old")));
const label = $derived(
	range ? `Show thread on lines ${range.start} through ${range.end}` : "",
);
</script>

{#snippet pill(marker: LineMarker, available = false)}
	<span
		class="thread-marker"
		class:available
		aria-hidden="true"
		style:--thread-tone={threadToneColor(marker.tone)}
		>{marker.count}</span
	>
{/snippet}

<span class="thread-marker-cell" style:width={width}>
	{#if marker && next && onactivate}
		<Button
			variant="ghost"
			size="xs"
			icon
			tabindex={0}
			aria-label={label}
			aria-current={shown === -1 ? undefined : "true"}
			title={label}
			onclick={(event) => onactivate(next, event.detail === 0)}
		>
			{@render pill(marker, shown === -1)}
		</Button>
	{:else if marker}
		{@render pill(marker)}
	{/if}
</span>

<style>
/* A caption pill inside the row's own line box, so the row keeps the height
     the model computed for it. */
.thread-marker-cell {
	display: inline-flex;
	flex: none;
	align-self: stretch;
	align-items: center;
	user-select: none;
}
.thread-marker {
	display: block;
	min-width: calc(4 * var(--u));
	padding-inline: var(--space-1);
	border-radius: var(--radius);
	background: var(--thread-tone);
	color: var(--color-on-accent);
	font-family: var(--font-sans);
	font-size: var(--text-caption);
	line-height: var(--text-caption--line-height);
	font-weight: var(--weight-semibold);
	text-align: center;
}
.thread-marker.available {
	background: transparent;
	color: var(--thread-tone);
	box-shadow: inset 0 0 0 1px
		color-mix(in oklch, var(--thread-tone) 55%, transparent);
}
</style>
