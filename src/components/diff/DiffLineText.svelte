<script lang="ts" module>
import type { DiffLine } from "../../lib/command-replies.js";
import type { DiffMatch } from "../../lib/diff/diff-find.js";
import { codeLine } from "../../lib/diff/diff-line.js";
import {
	invisibleKind,
	marksOnlyWhitespace,
	splitInvisibles,
	trailingWhitespaceStart,
} from "../../lib/diff/invisibles.js";
import WhitespaceGlyphs from "./WhitespaceGlyphs.svelte";

export { diffLineText };
</script>

{#snippet spanText(
	text: string,
	invisibles: boolean,
	trailFrom: number,
	classes = "",
	changed = false,
)}
	{#if invisibles}
		{#each splitInvisibles(text, trailFrom) as segment}
			<span
				class={classes}
				data-changed-word={changed ? "" : undefined}
				data-invisible={invisibleKind(segment)}
				>{segment.isInvisible ? segment.glyph : segment.text}</span
			>
		{/each}
	{:else if classes}
		<span class={classes} data-changed-word={changed ? "" : undefined}
			>{text}</span
		>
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
		{@const onlyWhitespaceMarked = marksOnlyWhitespace(
			line.content,
			line.spans,
		)}
		{#each spans as span}
			{@const text = line.content.slice(
				Math.max(from, span.start),
				Math.min(to, span.end),
			)}
			{@const classes =
				span.syntax_class + (span.emphasized ? ` ${changedWord}` : "")}
			{#if span.emphasized && onlyWhitespaceMarked && !invisibles}
				<span class={classes} data-changed-word
					><WhitespaceGlyphs {text} trailingStart={text.length} /></span
				>
			{:else}
				{@render spanText(
					text,
					invisibles,
					trail - Math.max(from, span.start),
					classes,
					span.emphasized,
				)}
			{/if}
		{/each}
	{:else}
		{@const trail = trailingWhitespaceStart(codeLine(line))}
		{@render spanText(line.content.slice(from, to), invisibles, trail - from)}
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
			>{@render spanText(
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

/* Each space or tab shows as one glyph, · or →, in the line's text, so a selection
   paints over it like any other character. Copy reads the row's own text. */
[data-invisible] {
	color: var(--color-invisible);
}

[data-invisible="trailing"] {
	background-color: var(--color-trailing-ws-bg);
	color: var(--color-trailing-ws-fg);
}

/* Trailing whitespace inside a word patch keeps the patch color: its own red
     tint on top would take the glyph below AAA on a selected line, and the
     patch plus the marker glyph already say everything the tint said. */
.word-add[data-invisible="trailing"] {
	background-color: var(--color-diff-word-add-bg);
}
.word-delete[data-invisible="trailing"] {
	background-color: var(--color-diff-word-delete-bg);
}

mark [data-invisible] {
	color: var(--color-on-accent);
}
</style>
