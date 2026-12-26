<script lang="ts">
import {
	type ReviewTone,
	threadToneColor,
} from "../../lib/review/review-filter.js";

interface Props {
	count: number;
	tone: ReviewTone;
	counted: string;
}

const { count, tone, counted }: Props = $props();
</script>

<span
	class="toolbar-badge"
	role="img"
	style:--thread-tone={threadToneColor(tone)}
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
	box-shadow: 0 0 0 2px var(--color-surface);
	background: var(--thread-tone);
	color: var(--color-on-accent);
	font-size: var(--text-caption);
	font-weight: var(--weight-semibold);
	line-height: var(--leading-none);
}
</style>
