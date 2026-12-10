<script lang="ts" module>
import type { DiffMatch } from "../../lib/diff-find.js";
import {
	codeLine,
	splitInvisibles,
	trailingWhitespaceStart,
} from "../../lib/diff-utils.js";
import type { DiffLine } from "../../lib/types.js";

export { diffLineText };
</script>

{#snippet spanText(
	text: string,
	classes: string,
	invisibles: boolean,
	trailFrom: number,
)}
	{#if invisibles}
		{@const trail = Math.max(0, trailFrom)}
		{#each [
			...splitInvisibles(text.slice(0, trail), false),
			...splitInvisibles(text.slice(trail), true),
		] as segment}
			<span
				class="{classes}{segment.isInvisible
					? " invisible-char"
					: ""}{segment.isTrailing ? " trailing-ws" : ""}"
				>{segment.isInvisible ? segment.glyph : segment.text}</span
			>
		{/each}
	{:else if classes}
		<span class={classes}>{text}</span>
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
		{@const spans = line.spans.filter(
			(span) => span.start < to && from < span.end,
		)}
		{#each spans as span}
			{@const text = line.content.slice(
				Math.max(from, span.start),
				Math.min(to, span.end),
			)}
			{@const classes =
				span.syntax_class +
				(span.emphasized
					? line.origin === "Add"
						? " word-add"
						: " word-delete"
					: "")}
			{@render spanText(
				text,
				classes,
				invisibles,
				trail - Math.max(from, span.start),
			)}
		{/each}
	{:else}
		{@const trail = trailingWhitespaceStart(codeLine(line))}
		{@render spanText(
			line.content.slice(from, to),
			"",
			invisibles,
			trail - from,
		)}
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
				"",
				invisibles,
				Number.POSITIVE_INFINITY,
			)}</mark
		><span>{@render tokens(line, invisibles, match.end)}</span>
	{:else}
		{@render tokens(line, invisibles)}
	{/if}<span class="line-end" aria-hidden="true">{"\t"}</span>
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
	border-radius: var(--radius);
}
.word-delete {
	background-color: var(--color-diff-word-delete-bg);
	border-radius: var(--radius);
}

/* Each space or tab shows as one glyph, · or →, in the line's text, so a selection
   paints over it like any other character. Copy reads the row's own text. */
.invisible-char {
	color: var(--color-invisible);
}

/* Trailing whitespace warning (Phase 63 -- D-12) */
.trailing-ws {
	background-color: var(--color-trailing-ws-bg);
	color: var(--color-trailing-ws-fg);
}

/* The primary diff color clears AAA on a word patch. The scoped rule
   outweighs the global syntax classes and comes after the whitespace colors. */
.word-add,
.word-delete {
	color: var(--color-diff-text);
}
/* Trailing whitespace inside a word patch keeps the patch color: its own red
     tint on top would take the glyph below AAA on a selected line, and the
     patch plus the marker glyph already say everything the tint said. */
.word-add.trailing-ws {
	background-color: var(--color-diff-word-add-bg);
}
.word-delete.trailing-ws {
	background-color: var(--color-diff-word-delete-bg);
}

mark .invisible-char {
	color: var(--color-on-accent);
}
</style>
