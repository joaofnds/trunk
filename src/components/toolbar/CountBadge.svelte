<script lang="ts">
import type { ReviewTone } from "../../lib/review/review-filter.js";

interface Props {
	count: number;
	/** The most urgent state among the comments counted. */
	tone: ReviewTone;
	/** What the count is of, after the number. */
	counted: string;
}

let { count, tone, counted }: Props = $props();
</script>

<span
	class="toolbar-badge tone-{tone}"
	role="img"
	aria-label="{count} {counted}"
	>{count}</span
>

<style>
.toolbar-badge {
	position: absolute;
	top: calc(-2 * var(--u));
	right: calc(-2 * var(--u));
	min-width: calc(4 * var(--u));
	height: calc(4 * var(--u));
	padding: 0 var(--space-1);
	display: flex;
	align-items: center;
	justify-content: center;
	border-radius: var(--radius-pill);
	/* A ring of the bar's own color parts the badge from the button it sits
	   on, pressed or not. */
	box-shadow: 0 0 0 2px var(--color-surface);
	background: var(--color-accent);
	color: var(--color-on-accent);
	font-size: var(--text-caption);
	font-weight: var(--weight-semibold);
	line-height: var(--leading-none);
}

.toolbar-badge.tone-open {
	background: var(--color-thread-open);
}
.toolbar-badge.tone-addressed {
	background: var(--color-thread-addressed);
}
.toolbar-badge.tone-done {
	background: var(--color-thread-done);
}
.toolbar-badge.tone-dismissed {
	background: var(--color-thread-dismissed);
}
.toolbar-badge.tone-stale {
	background: var(--color-thread-stale);
}
</style>
