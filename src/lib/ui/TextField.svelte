<script lang="ts" module>
export type TextFieldVariant = "field" | "title" | "palette" | "bare";
export type TextFieldSize = "sm" | "md" | "lg";
</script>

<script lang="ts">
import type { Snippet } from "svelte";
import type { HTMLInputAttributes } from "svelte/elements";

type Props = Omit<HTMLInputAttributes, "class" | "style" | "size" | "value"> & {
	value?: string;
	variant?: TextFieldVariant;
	size?: TextFieldSize;
	/** A 12px glyph before the text, inside the field's frame. */
	leading?: Snippet;
	/** A short mark after the text, inside the field's frame, as a character
	 *  count. The text stops short of the room it keeps for it. */
	trailing?: Snippet;
};

let {
	value = $bindable(),
	variant = "field",
	size = "md",
	type = "text",
	leading,
	trailing,
	...rest
}: Props = $props();

const FRAME = "bg-bg shadow-field rounded";
const RING =
	"focus-visible:outline-2 focus-visible:-outline-offset-1 focus-visible:outline-accent";
const DISABLED = "disabled:text-text-disabled disabled:cursor-default";

const HEIGHTS: Record<TextFieldSize, string> = {
	sm: "h-control-sm",
	md: "h-control",
	lg: "h-control-lg",
};

const VARIANTS: Record<TextFieldVariant, string> = {
	field: `w-full min-w-0 px-2 text-callout text-text ${FRAME} ${RING}`,
	title: `w-full min-w-0 px-1 text-title font-semibold text-text-strong ${FRAME} ${RING}`,
	palette:
		"shrink-0 w-full px-3 py-2 bg-surface-raised border-b border-border text-body text-text focus:outline-hidden",
	bare: "w-full min-w-0 bg-transparent focus:outline-hidden",
};

const SIZED: Record<TextFieldVariant, boolean> = {
	field: true,
	title: true,
	palette: false,
	bare: false,
};

/* The input fills the frame and the glyph and the mark let a press through, so
   a press anywhere on the field lands in the text. */
const OVERLAID = `col-start-1 row-start-1 w-full min-w-0 text-callout text-text ${FRAME} ${RING}`;
const INSETS = {
	leading: "pl-6 pr-2",
	trailing: "pl-2 marked",
	both: "pl-6 marked",
};
const GLYPH =
	"col-start-1 row-start-1 flex self-center justify-self-start pl-2 pointer-events-none text-text-subtle";
const MARK =
	"col-start-1 row-start-1 flex self-center justify-self-end pr-2 pointer-events-none";

const inset = $derived(
	leading && trailing ? "both" : leading ? "leading" : "trailing",
);
</script>

{#if leading || trailing}
	<div class="grid w-full min-w-0">
		<input
			{type}
			class={[OVERLAID, INSETS[inset], HEIGHTS[size], DISABLED]}
			bind:value
			{...rest}
		>
		{#if leading}
			<span class={GLYPH} aria-hidden="true">{@render leading()}</span>
		{/if}
		{#if trailing}
			<span class={MARK}>{@render trailing()}</span>
		{/if}
	</div>
{:else}
	<input
		{type}
		class={[VARIANTS[variant], SIZED[variant] ? HEIGHTS[size] : null, DISABLED]}
		bind:value
		{...rest}
	>
{/if}

<style>
.marked {
	padding-right: var(--field-mark-gutter);
}
</style>
