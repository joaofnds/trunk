<script lang="ts" module>
export type ChipTone = "accent" | "neutral" | "lane" | "lane-hollow";
</script>

<script lang="ts">
import type { Snippet } from "svelte";
import type { HTMLButtonAttributes } from "svelte/elements";

interface ButtonChip extends Omit<HTMLButtonAttributes, "class" | "style"> {
	readonly variant?: "button";
	/** `accent` for the chip a row leads with; `neutral` for the ones beside it;
	 *  `lane` for a ref drawn in its graph lane's colour, read from `--lane`;
	 *  `lane-hollow` for the same chip with no fill, for a thing kept aside. */
	readonly tone?: ChipTone;
	readonly truncate?: boolean;
}

interface LabelChip {
	readonly variant: "label";
	readonly tone?: ChipTone;
	readonly truncate?: boolean;
	readonly type?: never;
	readonly children: Snippet;
}

let {
	variant = "button",
	tone = "accent",
	truncate = false,
	type = "button",
	children,
	...rest
}: ButtonChip | LabelChip = $props();

const FRAME =
	"inline-flex items-center gap-1 h-control-sm rounded-full border text-small";

const BUTTON =
	"chip-button px-2 cursor-pointer " +
	"focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-accent";

const LABEL = "px-2";

const SHRINK = "chip-truncate min-w-0 flex-1 max-w-max";

const TONES: Record<ChipTone, string> = {
	accent: "border-chip-accent-border bg-chip-accent-bg text-accent-strong",
	neutral: "border-border bg-muted-bg text-text",
	lane: "chip-lane",
	"lane-hollow": "chip-lane chip-hollow",
};

/* A lane chip stands for the graph's ref pill, so it takes that pill's face. */
const FACES: Record<ChipTone, string> = {
	accent: "font-mono",
	neutral: "font-mono",
	lane: "font-sans font-semibold",
	"lane-hollow": "font-sans font-semibold",
};

const HOVERS: Record<ChipTone, string> = {
	accent: "hover:bg-chip-accent-bg-hover",
	neutral: "hover:bg-muted-bg-hover",
	lane: "chip-lane-hover",
	"lane-hollow": "chip-hollow-hover",
};
</script>

<!--
	A pill that names a ref or a commit and acts on it. Its children are a
	glyph and the name or short SHA.
-->
{#if variant === "label"}
	<span
		class={[FRAME, LABEL, TONES[tone], FACES[tone], truncate ? SHRINK : null]}
		>{@render children?.()}</span
	>
{:else}
	<button
		{type}
		class={[
			FRAME,
			BUTTON,
			TONES[tone],
			FACES[tone],
			HOVERS[tone],
			truncate ? SHRINK : null,
		]}
		{...rest}
	>
		{@render children?.()}
	</button>
{/if}

<style>
/* A glyph leading the name stands in for some of the padding before it. */
.chip-button:has(> :global(svg:first-child)) {
	padding-inline-start: var(--space-1);
}

.chip-lane {
	color: var(--lane);
	border-color: color-mix(in oklch, var(--lane) 45%, transparent);
	background: color-mix(in oklch, var(--lane) 14%, transparent);
}

/* A lane chip deepens its own tint under the pointer, as the accent chip does,
   since its color is what it is. */
.chip-lane-hover:hover {
	background: color-mix(in oklch, var(--lane) 22%, transparent);
}

.chip-lane[aria-expanded="false"] {
	background: color-mix(in oklch, var(--lane) 22%, transparent);
}

.chip-lane-hover[aria-expanded="false"]:hover {
	background: color-mix(in oklch, var(--lane) 25%, transparent);
}

/* A hollow lane chip keeps the lane's ring and drops its fill, so it reads as
   the same group set aside. It takes a fainter tint under the pointer than
   the filled chip rests in, so a hovered hollow chip still reads as hollow. */
.chip-hollow {
	background: transparent;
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
