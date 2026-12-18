<script lang="ts">
import Check from "@lucide/svelte/icons/check";
import { initials } from "../lib/initials.js";

interface Props {
	name: string;
	/** Diameter in px. */
	size?: number;
	/** Draws a check in place of the initials, for the row a list has chosen. */
	checked?: boolean;
}

let { name, size = 18, checked = false }: Props = $props();
</script>

<span
	class="avatar"
	aria-hidden="true"
	style:width="{size}px"
	style:height="{size}px"
	style:font-size="{Math.round(size * 0.5)}px"
	>{#if checked}
		<Check size={12} />
	{:else}
		{initials(name)}
	{/if}</span
>

<style>
.avatar {
	flex-shrink: 0;
	display: inline-flex;
	align-items: center;
	justify-content: center;
	border-radius: var(--radius-pill);
	background: var(--color-surface-chip);
	color: var(--color-text-strong);
	box-shadow: inset 0 0 0 1px var(--color-border);
	font-family: var(--font-sans);
	font-weight: var(--weight-semibold);
	letter-spacing: var(--tracking-wide);
	line-height: var(--leading-none);
	user-select: none;
}
</style>
