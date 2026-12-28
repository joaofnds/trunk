<script lang="ts">
import { invisibleKind, splitInvisibles } from "../../lib/diff/invisibles.js";

interface Props {
	text: string;
	/** Counted from the start of `text`. */
	trailingStart: number;
}

const { text, trailingStart }: Props = $props();
</script>

{#each splitInvisibles(text, trailingStart) as segment}
	{#if segment.isInvisible}
		{#each segment.text as whitespace, i}
			<span
				class="relative"
				data-invisible={invisibleKind(segment)}
				class:bg-trailing-ws-bg={segment.isTrailing}
				data-glyph={segment.glyph[i]}
				>{whitespace}</span
			>
		{/each}
	{:else}
		{segment.text}
	{/if}
{/each}

<style>
/* The glyph floats over a real space or tab, so the text takes the same room with
   the glyphs as without them. */
[data-invisible]::before {
	position: absolute;
	content: attr(data-glyph);
	color: var(--color-invisible);
}
[data-invisible="trailing"]::before {
	color: var(--color-trailing-ws-fg);
}
</style>
