<script lang="ts" module>
import type { TextFont } from "../text-measure.js";

export type ChipTone =
	| "accent"
	| "neutral"
	| "warning"
	| "lane"
	| "lane-hollow";

const NAME_FONT: TextFont = {
	family: "mono",
	weight: "regular",
	step: "small",
};
const LANE_FONT: TextFont = {
	family: "sans",
	weight: "semibold",
	step: "small",
};

/** What a chip sets its name in, for a caller that measures one. */
export const CHIP_FONTS: Record<ChipTone, TextFont> = {
	accent: NAME_FONT,
	neutral: NAME_FONT,
	warning: { ...NAME_FONT, family: "sans" },
	lane: LANE_FONT,
	"lane-hollow": LANE_FONT,
};
</script>

<script lang="ts">
import { setLucideProps } from "@lucide/svelte/context";
import type { Snippet } from "svelte";
import type { HTMLButtonAttributes } from "svelte/elements";
import { TEXT_GLYPH } from "./glyph-sizes.js";

interface ButtonChip
	extends Omit<HTMLButtonAttributes, "class" | "style" | "title"> {
	readonly variant?: "button";
	readonly tooltip?: string;
	readonly tone?: ChipTone;
	readonly truncate?: boolean;
}

interface LabelChip {
	readonly variant: "label";
	readonly tooltip?: never;
	readonly tone?: ChipTone;
	readonly truncate?: boolean;
	readonly type?: never;
	readonly tabindex?: never;
	readonly children: Snippet;
}

const {
	variant = "button",
	tone = "accent",
	truncate = false,
	tooltip,
	type = "button",
	tabindex = 0,
	children,
	...rest
}: ButtonChip | LabelChip = $props();

setLucideProps({ size: TEXT_GLYPH });

const FRAME =
	"inline-flex items-center gap-1 h-control-sm rounded-full border text-small";

const BUTTON =
	"chip-button px-2 cursor-pointer " +
	"transition-colors active:transition-none motion-reduce:transition-none " +
	"focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-accent";

const LABEL = "px-2";

const SHRINK = "chip-truncate min-w-0 flex-1 max-w-max";

const TONES: Record<ChipTone, string> = {
	accent: "border-chip-accent-border bg-chip-accent-bg text-accent-strong",
	neutral: "border-border bg-muted-bg text-text",
	warning: "border-warning-border bg-warning-bg text-warning",
	lane: "chip-lane chip-lane-tint",
	"lane-hollow": "chip-lane",
};

const FACES: Record<ChipTone, string> = {
	accent: "font-mono",
	neutral: "font-mono",
	warning: "font-sans",
	lane: "font-sans font-semibold",
	"lane-hollow": "font-sans font-semibold",
};

const HOVERS: Record<ChipTone, string> = {
	accent: "hover:bg-chip-accent-bg-hover",
	neutral: "hover:bg-muted-bg-hover",
	warning: "hover:bg-warning-bg-hover",
	lane: "chip-lane-hover",
	"lane-hollow": "chip-hollow-hover",
};
</script>

{#if variant === "label"}
	<span
		class={[FRAME, LABEL, TONES[tone], FACES[tone], truncate ? SHRINK : null]}
		>{@render children?.()}</span
	>
{:else}
	<button
		{type}
		{tabindex}
		class={[
			FRAME,
			BUTTON,
			TONES[tone],
			FACES[tone],
			HOVERS[tone],
			truncate ? SHRINK : null,
		]}
		data-tooltip={tooltip}
		{...rest}
	>
		{@render children?.()}
	</button>
{/if}

<style>
.chip-button:has(> :global(svg:first-child)) {
	padding-inline-start: var(--space-1);
}

.chip-lane {
	color: var(--lane);
	border-color: color-mix(in oklch, var(--lane) 45%, transparent);
}

.chip-lane-tint {
	background: color-mix(in oklch, var(--lane) 14%, transparent);
}

.chip-lane-hover:hover {
	background: color-mix(in oklch, var(--lane) 22%, transparent);
}

.chip-lane[aria-expanded="false"] {
	background: color-mix(in oklch, var(--lane) 22%, transparent);
}

.chip-lane-hover[aria-expanded="false"]:hover {
	background: color-mix(in oklch, var(--lane) 25%, transparent);
}

.chip-hollow-hover:hover {
	background: color-mix(in oklch, var(--lane) 8%, transparent);
}

.chip-truncate > :global(svg) {
	flex-shrink: 0;
}

.chip-truncate > :global(:not(svg)) {
	min-width: 0;
	overflow: hidden;
	text-overflow: ellipsis;
	white-space: nowrap;
}
</style>
