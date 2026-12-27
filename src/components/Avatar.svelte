<script lang="ts">
import { initials } from "../lib/initials.js";

interface Props {
	name: string;
	size?: 16 | 18 | 22;
	tone?: "neutral" | "author";
}

const { name, size = 18, tone = "neutral" }: Props = $props();
</script>

<span
	class="avatar"
	class:colored={tone === "author"}
	aria-hidden="true"
	style:width="{size}px"
	style:height="{size}px"
	style:--avatar-text="{size / 2}px"
	>{initials(name)}</span
>

<style>
.avatar {
	font-size: var(--avatar-text);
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
