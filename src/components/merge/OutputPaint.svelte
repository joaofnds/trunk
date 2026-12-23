<script lang="ts">
import { trailingWhitespaceStart } from "../../lib/diff/invisibles.js";
import type { LineSpans } from "../../lib/merge/merge-output-syntax.svelte.js";
import MergeText from "./MergeText.svelte";
import MergeWhitespaceWindow from "./MergeWhitespaceWindow.svelte";

interface Props {
	lines: readonly string[];
	spans: LineSpans | null;
	showInvisibles: boolean;
	/** Whether the text is long enough to mark only the whitespace in view. */
	windowed: boolean;
}

let { lines, spans, showInvisibles, windowed }: Props = $props();
</script>

{#each lines as line, i}
	{@const trailing = showInvisibles
		? trailingWhitespaceStart(line)
		: line.length}
	{@const highlighted = spans?.[i + 1] ?? []}
	{#snippet paint(start: number, end: number)}
		{#if highlighted.length}
			{#each highlighted.filter(
				(span) => span.end > start && span.start < end,
			) as span}
				{@const from = Math.max(start, span.start)}
				<span class={span.syntax_class}
					><MergeText
						text={line.slice(from, Math.min(end, span.end))}
						{showInvisibles}
						trailingStart={trailing - from}
					/></span
				>
			{/each}
		{:else}
			<MergeText
				text={line.slice(start, end)}
				{showInvisibles}
				trailingStart={trailing - start}
			/>
		{/if}
	{/snippet}
	{#if i > 0}
		{"\n"}
	{/if}{#if windowed}
		<MergeWhitespaceWindow text={line} children={paint} />
	{:else}
		{@render paint(0, line.length)}
	{/if}
{/each}
