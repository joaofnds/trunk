<script lang="ts">
import { on } from "svelte/events";
import type { BlockSource } from "../../lib/diff/markdown.js";
import type { RenderedBlock } from "../../lib/diff/rendered-blocks.js";
import type { RenderedChanges } from "../../lib/diff/rendered-changes.svelte.js";
import { externalLinks } from "../../lib/external-links.js";
import { markup } from "../../lib/markup.js";
import { proseTooltips } from "../../lib/tooltip/prose-tooltips.js";

interface Props {
	block: RenderedBlock;
	/** The change a jump lands on this block for, or null when it lands on
	 *  another block or nothing changed. */
	change: number | null;
	changes: RenderedChanges;
	oncontextmenu: (event: MouseEvent, source: BlockSource) => void;
}

const { block, change, changes, oncontextmenu }: Props = $props();

// A block is prose, not a control, so its context menu is a shortcut: the
// keyboard reaches the same lines' history through the source view.
function sourceMenu(node: HTMLElement) {
	return on(node, "contextmenu", (event) => oncontextmenu(event, block.source));
}
</script>

<div
	data-testid="rendered-block"
	class="rendered-block"
	class:md-added={block.tint === "added"}
	class:md-removed={block.tint === "removed"}
	data-wash={block.wash ? undefined : "none"}
	data-lit={changes.lit(change) ? "" : undefined}
	{@attach externalLinks}
	{@attach changes.mark(change)}
	{@attach sourceMenu}
>
	<div
		class="markdown-body"
		data-prose
		{@attach proseTooltips(markup(block.html))}
	>
		{@html markup(block.html)}
	</div>
</div>

<style>
/* No background: this rule outranks the added and removed tints in
   rendered-changes.css. No overflow either: a clipped axis makes the block a
   scroll container, whose row can then shrink below its content. */
.rendered-block {
	--md-prose-inset: var(--space-4);
	padding: var(--space-2) var(--md-prose-inset);
	min-width: 0;
}
.rendered-block[data-lit] {
	animation: hunk-flash var(--diff-flash-duration) ease-out;
}
@media (prefers-reduced-motion: reduce) {
	.rendered-block[data-lit] {
		animation-timing-function: step-end;
	}
}
@keyframes hunk-flash {
	from {
		background-color: var(--color-hunk-flash);
	}
}
.markdown-body {
	font-size: var(--text-body);
}
/* The item, table row or line of code the backend puts where it folded others away. */
.markdown-body :global(.rendered-fold-note) {
	color: var(--color-text-muted);
	font-family: var(--font-prose);
	font-size: var(--text-small);
	font-style: italic;
	letter-spacing: var(--tracking-wide);
}
.markdown-body :global(li.rendered-fold-note) {
	list-style: none;
}
.markdown-body :global(tr.rendered-fold-note td) {
	text-align: center;
}
</style>
