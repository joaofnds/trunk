<script lang="ts">
import type { MergedSpan } from "../../lib/command-replies.js";
import {
	marksOnlyWhitespace,
	trailingWhitespaceStart,
} from "../../lib/diff/invisibles.js";
import { selectionBand } from "../../lib/diff/selection-band.svelte.js";
import type { SideLine } from "../../lib/merge/merge-side-rows.js";
import type { WrappedLines } from "../../lib/merge/wrapped-lines.svelte.js";
import MergeText from "./MergeText.svelte";

interface Props {
	line: SideLine;
	spans: readonly MergedSpan[] | undefined;
	index: number;
	wraps: boolean;
	wrapped: WrappedLines;
	showInvisibles: boolean;
}

const { line, spans, index, wraps, wrapped, showInvisibles }: Props = $props();

const text = $derived(line.text.replace(/\r$/, ""));
const trailing = $derived(
	showInvisibles ? trailingWhitespaceStart(text) : text.length,
);
const onlyWhitespaceMarked = $derived(marksOnlyWhitespace(text, spans ?? []));
</script>

<span
	class="cursor-text pl-1 flex-1 min-w-0 overflow-x-clip text-diff-text"
	data-code-line
	data-row={index}
	class:whitespace-pre={!wraps}
	class:whitespace-break-spaces={wraps}
	class:self-start={wraps}
	class:break-all={wraps}
	{@attach wrapped.watch(line)}
	{@attach selectionBand(index)}
	>{#if spans?.length}
		{#each spans as span}
			{@const token = text.slice(span.start, span.end)}
			{#if span.emphasized}
				<mark class="merge-word {span.syntax_class}"
					><MergeText
						text={token}
						showInvisibles={showInvisibles || onlyWhitespaceMarked}
						trailingStart={trailing - span.start}
					/></mark
				>
			{:else}
				<span class={span.syntax_class}
					><MergeText
						text={token}
						{showInvisibles}
						trailingStart={trailing - span.start}
					/></span
				>
			{/if}
		{/each}
	{:else}
		<MergeText {text} {showInvisibles} trailingStart={trailing} />
	{/if}<span class="line-end" data-line-end aria-hidden="true"
		>{"\t"}</span
	></span
>

<style>
/* The line's break, drawn as a tab wider than any side, so that a press
   anywhere beside the text lands before the break rather than after it. When
   the side wraps, the mark takes pre-wrap, where white
   space that ends a line hangs past its edge, since break-spaces lets a tab
   wrap onto a line box of its own, which would grow every row. */
.line-end {
	tab-size: var(--code-tab-stop);
}
.whitespace-break-spaces > .line-end {
	white-space: pre-wrap;
}

.merge-word {
	--color-trailing-ws-bg: transparent;
	background-color: var(--merge-word-bg);
}
</style>
