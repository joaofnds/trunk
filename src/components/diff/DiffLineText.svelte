<script lang="ts" module>
import type { DiffLine } from "../../lib/command-replies.js";
import type { DiffMatch } from "../../lib/diff/diff-find.js";
import { codeLine } from "../../lib/diff/diff-line.js";
import {
	invisibleKind,
	splitInvisibles,
	trailingWhitespaceStart,
} from "../../lib/diff/invisibles.js";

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
		{#each spans as span}
			{@const text = line.content.slice(
				Math.max(from, span.start),
				Math.min(to, span.end),
			)}
			{@const classes =
				span.syntax_class + (span.emphasized ? ` ${changedWord}` : "")}
			{@render spanText(
				text,
				invisibles,
				trail - Math.max(from, span.start),
				classes,
				span.emphasized,
			)}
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
	{/if}<span class="line-end" data-line-end aria-hidden="true">{"\t"}</span>
{/snippet}

<style>
/* The line's break, drawn as a tab wider than any code cell. A selection that
   runs on past a line paints it to the cell's clipped right edge, a blank line
   all the way across, and a press beside the text still lands before it. */
.line-end {
	tab-size: var(--code-tab-stop);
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
