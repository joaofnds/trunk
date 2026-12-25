<script lang="ts" module>
type TextFieldVariant = "field" | "title" | "palette" | "bare";
type TextFieldSize = "sm" | "md" | "lg";
type TextFieldType = "text" | "search" | "email" | "url" | "tel" | "password";

export const FIELD_FRAME = "bg-bg read-only:bg-muted-bg shadow-field rounded";
export const FIELD_FOCUS =
	"focus:shadow-field-focus not-read-only:focus:outline-hidden read-only:focus-visible:outline-2 read-only:focus-visible:-outline-offset-1 read-only:focus-visible:outline-accent";
export const FIELD_DISABLED =
	"disabled:text-text-disabled disabled:placeholder:text-text-disabled disabled:cursor-default";
</script>

<script lang="ts">
import type { Snippet } from "svelte";
import type { HTMLInputAttributes } from "svelte/elements";
import { inputMethodTakes } from "../keyboard.js";

type Shared = Omit<
	HTMLInputAttributes,
	"class" | "style" | "size" | "value" | "type"
> & {
	readonly value?: string;
	readonly type?: TextFieldType;
	readonly ref?: HTMLInputElement | null | undefined;
};

type Field = Shared & {
	readonly variant?: "field";
	readonly size?: TextFieldSize;
	/** A 12px glyph before the text, inside the field's frame. */
	readonly leading?: Snippet;
	/** A short mark after the text, inside the field's frame, as a character
	 *  count. The text stops short of the room it keeps for it. */
	readonly trailing?: Snippet;
	/** Sets the text in the text font, for a line of a message rather than a
	 *  name or a filter. */
	readonly prose?: boolean;
};

type Title = Shared & {
	readonly variant: "title";
	readonly size?: TextFieldSize;
	readonly leading?: never;
	readonly trailing?: never;
	readonly prose?: never;
};

type Unframed = Shared & {
	readonly variant: "palette" | "bare";
	readonly size?: never;
	readonly leading?: never;
	readonly trailing?: never;
	readonly prose?: never;
};

type Props = Field | Title | Unframed;

let {
	value = $bindable(),
	ref = $bindable(),
	variant = "field",
	size = "md",
	type = "text",
	leading,
	trailing,
	prose = false,
	onkeydown,
	...rest
}: Props = $props();

function pressed(event: KeyboardEvent & { currentTarget: HTMLInputElement }) {
	if (!inputMethodTakes(event)) onkeydown?.(event);
}

const FIELD = `w-full min-w-0 text-callout text-text ${FIELD_FRAME} ${FIELD_FOCUS}`;

const HEIGHTS: Record<TextFieldSize, string> = {
	sm: "h-control-sm",
	md: "h-control",
	lg: "h-control-lg",
};

const VARIANTS: Record<TextFieldVariant, string> = {
	field: `${FIELD} px-2`,
	title: `w-full min-w-0 px-1 text-title font-semibold text-text-strong ${FIELD_FRAME} ${FIELD_FOCUS}`,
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
const OVERLAID = `col-start-1 row-start-1 ${FIELD}`;
const GLYPH =
	"col-start-1 row-start-1 flex self-center justify-self-start pl-2 pointer-events-none text-text-subtle";
const MARK =
	"col-start-1 row-start-1 flex self-center justify-self-end pr-2 pointer-events-none";
</script>

{#if leading || trailing}
	<div class="grid w-full min-w-0">
		<input
			{type}
			class={[
				OVERLAID,
				leading ? "pl-6" : "pl-2",
				trailing ? "mark-room" : "pr-2",
				HEIGHTS[size],
				prose ? "font-prose" : null,
				FIELD_DISABLED,
			]}
			bind:value
			bind:this={ref}
			onkeydown={pressed}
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
		class={[
			VARIANTS[variant],
			SIZED[variant] ? HEIGHTS[size] : null,
			prose ? "font-prose" : null,
			FIELD_DISABLED,
		]}
		bind:value
		bind:this={ref}
		onkeydown={pressed}
		{...rest}
	>
{/if}

<style>
.mark-room {
	padding-right: var(--field-mark-gutter);
}
</style>
