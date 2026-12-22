<script lang="ts">
import { initials } from "../lib/initials.js";

interface Props {
	name: string;
	/** Diameter in px. */
	size?: number;
	/** `author` fills it with the color an ancestor hands it through
	 *  `--author`, where the color tells one author from another. */
	tone?: "neutral" | "author";
}

let { name, size = 18, tone = "neutral" }: Props = $props();
</script>

<span
	class="avatar"
	class:colored={tone === "author"}
	aria-hidden="true"
	style:width="{size}px"
	style:height="{size}px"
	style:font-size="{Math.round(size * 0.5)}px"
	>{initials(name)}</span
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
.colored {
	background: var(--author);
	color: var(--color-bg);
	box-shadow: none;
}
</style>
