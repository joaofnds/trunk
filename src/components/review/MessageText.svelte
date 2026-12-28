<script lang="ts">
import { externalLinks } from "../../lib/external-links.js";
import { type Markup, markup } from "../../lib/markup.js";
import {
	linkCommitReferences,
	reviewCommitLinks,
} from "../../lib/review/review-commit-links.svelte.js";
import { proseTooltips } from "../../lib/tooltip/prose-tooltips.js";

interface Props {
	of: "comment" | "reply";
	rendered: Markup;
	dimmed: boolean;
}

const { of, rendered, dimmed }: Props = $props();

const commitLinks = reviewCommitLinks();
</script>

<div
	class="message-text markdown-body"
	class:message-text-dimmed={dimmed}
	data-prose
	data-message-text={of}
	{@attach externalLinks}
	{@attach proseTooltips(markup(rendered))}
	{@attach linkCommitReferences(commitLinks, { source: markup(rendered) })}
	>{@html markup(rendered)}</div
>

<style>
.message-text {
	color: var(--color-text-strong);
	font-size: var(--text-body);
	line-height: var(--leading-prose);
	overflow-wrap: anywhere;
}
.message-text-dimmed {
	color: var(--color-text-subtle);
}
.message-text :global(:not(pre) > code) {
	padding: 0 0.2em;
	background: var(--color-surface-chip);
	color: var(--color-text-strong);
	font-size: 0.92em;
}
</style>
