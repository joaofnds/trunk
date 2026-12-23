<script lang="ts">
import Minus from "@lucide/svelte/icons/minus";
import Plus from "@lucide/svelte/icons/plus";
import type { DiffOrigin } from "../../lib/command-replies.js";
import type { LineMarker } from "../../lib/diff/line-marker.js";
import { threadToneColor } from "../../lib/review/review-filter.js";

interface Props {
	marker: LineMarker | null;
	origin: DiffOrigin;
}

let { marker, origin }: Props = $props();
</script>

<span class="thread-marker-cell"
	>{#if marker}
		<span
			class="thread-marker"
			aria-hidden="true"
			style:--thread-tone={threadToneColor(marker.tone)}
			>{marker.count}</span
		>
	{:else if origin === "Add" || origin === "Delete"}
		<span class="change-sign" aria-hidden="true">
			{#if origin === "Add"}
				<Plus size={12} class="text-diff-add" />
			{:else}
				<Minus size={12} class="text-diff-delete" />
			{/if}
		</span>
	{/if}</span
>

<style>
/* A caption pill inside the row's own line box, so the row keeps the height
     the model computed for it. */
.thread-marker-cell {
	display: inline-flex;
	flex: none;
	width: var(--diff-marker-width);
	align-self: stretch;
	align-items: center;
	user-select: none;
}
.change-sign {
	display: flex;
	align-items: center;
	align-self: flex-start;
	height: 1lh;
}
.thread-marker {
	min-width: calc(4 * var(--u));
	padding: 0 var(--space-1);
	border-radius: var(--radius);
	background: var(--thread-tone);
	color: var(--color-on-accent);
	font-family: var(--font-sans);
	font-size: var(--text-caption);
	line-height: var(--text-caption--line-height);
	font-weight: var(--weight-semibold);
	text-align: center;
}
</style>
