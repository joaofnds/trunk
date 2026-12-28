<script lang="ts" module>
import type { DiffLine } from "../../lib/command-replies.js";
import type { DiffMatch } from "../../lib/diff/diff-find.js";
import { codeLine } from "../../lib/diff/diff-line.js";
import { trailingWhitespaceStart } from "../../lib/diff/invisibles.js";
import WhitespaceGlyphs from "./WhitespaceGlyphs.svelte";

export { diffLineText };
</script>

{#snippet codeText(text: string, invisibles: boolean, trailingStart: number)}
	{#if invisibles}
		<WhitespaceGlyphs {text} {trailingStart} />
	{:else}
		{text}
	{/if}
{/snippet}

{#snippet tokens(
	line: DiffLine,
	invisibles: boolean,
	from = 0,
	to = codeLine(line).length,
)}
	{#if line.spans.length}
		{@const trail = trailingWhitespaceStart(codeLine(line))}
		{@const changedWord = line.origin === "Add" ? "word-add" : "word-delete"}
		{@const spans = line.spans.filter(
			(span) => span.start < to && from < span.end,
		)}
		{#each spans as span}
			{@const text = line.content.slice(
				Math.max(from, span.start),
				Math.min(to, span.end),
			)}
			{@const classes =
				span.syntax_class + (span.emphasized ? ` ${changedWord}` : "")}
			{@const trailingStart = trail - Math.max(from, span.start)}
			{#if classes}
				<span
					class={classes}
					data-changed-word={span.emphasized ? "" : undefined}
					>{@render codeText(text, invisibles, trailingStart)}</span
				>
			{:else}
				{@render codeText(text, invisibles, trailingStart)}
			{/if}
		{/each}
	{:else}
		{@const trail = trailingWhitespaceStart(codeLine(line))}
		{@render codeText(line.content.slice(from, to), invisibles, trail - from)}
	{/if}
{/snippet}

{#snippet diffLineText(
	line: DiffLine,
	invisibles: boolean,
	match: DiffMatch | null,
	endingNote: string | null,
)}
	{#if match}
		<span>{@render tokens(line, invisibles, 0, match.start)}</span
		><mark class="find-match" data-diff-match
			>{@render codeText(
				line.content.slice(match.start, match.end),
				invisibles,
				Number.POSITIVE_INFINITY,
			)}</mark
		><span>{@render tokens(line, invisibles, match.end)}</span>
	{:else}
		{@render tokens(line, invisibles)}
	{/if}{#if endingNote}
		<span class="ending-note" data-ending-note={endingNote}></span>
	{/if}<span class="line-end" data-line-end aria-hidden="true">{"\t"}</span>
{/snippet}

<style>
/* The line's break, drawn as a tab wider than any code cell, so that a press
   anywhere beside the text lands before the break rather than after it. */
.line-end {
	tab-size: var(--code-tab-stop);
}

/* Drawn as generated content, so that selecting, copying and finding in the line
   read only the code. The columns counted for it cover the space before the tag and
   its frame only while its letters stay smaller than the code's. */
.ending-note::before {
	content: " ";
}
.ending-note::after {
	content: attr(data-ending-note);
	display: inline-block;
	padding: 0.1em 0.2em;
	border: 1px solid color-mix(in oklch, var(--color-invisible) 40%, transparent);
	border-radius: var(--radius);
	color: var(--color-invisible);
	font-size: var(--text-caption);
	line-height: var(--leading-none);
	white-space: nowrap;
}

.word-add {
	background-color: var(--color-diff-word-add-bg);
}
.word-delete {
	background-color: var(--color-diff-word-delete-bg);
}

/* Trailing whitespace inside a word patch keeps the patch color: its own red
     tint on top would take the glyph below AAA on a selected line, and the
     patch plus the marker glyph already say everything the tint said. */
.word-add,
.word-delete {
	--color-trailing-ws-bg: transparent;
}

mark {
	--color-invisible: var(--color-on-accent);
}
</style>
