<script lang="ts" module>
import type { DiffMatch } from "../../lib/diff-find.js";
import {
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
	trailing: boolean,
)}
	{#if invisibles}
		{#each splitInvisibles(text, trailing) as segment}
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
	to = line.content.length,
)}
	{#if line.spans.length}
		{@const trail = invisibles
			? trailingWhitespaceStart(line.content)
			: line.content.length}
		{@const spans =
			from === 0 && to === line.content.length
				? line.spans
				: line.spans.filter((span) => span.start < to && from < span.end)}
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
			{@render spanText(text, classes, invisibles, span.end > trail)}
		{/each}
	{:else}
		{@render spanText(line.content.slice(from, to), "", invisibles, false)}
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
				false,
			)}</mark
		><span
			>{@render tokens(line, invisibles, match.end, line.content.length)}</span
		>
	{:else}
		{@render tokens(line, invisibles)}
	{/if}
{/snippet}

<style>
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
