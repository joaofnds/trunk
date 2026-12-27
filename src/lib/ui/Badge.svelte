<script lang="ts">
import type { Snippet } from "svelte";
import type { HTMLButtonAttributes } from "svelte/elements";

type Tone = "plain" | "muted";

interface ButtonBadge
	extends Omit<HTMLButtonAttributes, "class" | "style" | "title"> {
	readonly variant?: "button";
	readonly tone?: Tone;
	readonly tooltip?: string;
}

interface LabelBadge {
	readonly variant: "label";
	readonly tone?: Tone;
	readonly tooltip?: string;
	readonly type?: never;
	readonly tabindex?: never;
	readonly children: Snippet;
}

const {
	variant = "button",
	tone = "plain",
	type = "button",
	tabindex = 0,
	tooltip,
	children,
	...rest
}: ButtonBadge | LabelBadge = $props();

const FRAME =
	"inline-flex items-center h-control-xs px-1 rounded shrink-0 whitespace-nowrap bg-surface-chip font-mono text-caption";

const TONES: Record<Tone, string> = {
	plain: "font-medium text-text",
	muted: "font-regular text-text-muted",
};

const BUTTON =
	"cursor-pointer hover:text-text-strong " +
	"focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-accent";
</script>

{#if variant === "label"}
	<span class={[FRAME, TONES[tone]]} data-tooltip={tooltip}
		>{@render children?.()}</span
	>
{:else}
	<button
		{type}
		{tabindex}
		data-tooltip={tooltip}
		class={[FRAME, TONES[tone], BUTTON]}
		{...rest}
	>
		{@render children?.()}
	</button>
{/if}
