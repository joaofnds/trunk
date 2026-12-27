<script lang="ts" module>
type TextAreaVariant = "field" | "bare" | "code";
type TextAreaInset = "field" | "card";

/** The room a prose area keeps around its text: a field's, or a card's. */
export const AREA_INSETS: Record<TextAreaInset, string> = {
	field: "px-2 py-1",
	card: "px-3 py-2",
};

/** The inset a code area keeps from its edges. A caller that paints the area's
 *  text lays it at this inset, so the caret sits on the painted glyphs. */
export const CODE_INSET = "px-2 py-1";
</script>

<script lang="ts">
import type { HTMLTextareaAttributes } from "svelte/elements";
import { inputMethodTakes } from "../keyboard.js";
import { FIELD_FOCUS, FIELD_FRAME, type NamedField } from "./TextField.svelte";

type Shared = Omit<
	HTMLTextareaAttributes,
	"class" | "style" | "title" | "value" | "placeholder"
> & {
	readonly value?: string;
	readonly tooltip?: string | undefined;
	readonly ref?: HTMLTextAreaElement | null | undefined;
	readonly fill?: boolean;
};

type Code = Shared & {
	readonly variant: "code";
	readonly painted?: boolean;
	readonly placeholder?: never;
	readonly inset?: never;
	readonly grows?: never;
};

type Field = Shared & {
	readonly variant?: "field";
	readonly placeholder?: string | undefined;
	readonly painted?: never;
	readonly inset?: never;
	readonly grows?: never;
};

type Bare = Shared & {
	readonly variant: "bare";
	readonly placeholder?: string | undefined;
	readonly inset?: TextAreaInset;
	readonly grows?: boolean;
	readonly painted?: never;
};

type Props = NamedField & (Code | Field | Bare);

let {
	value = $bindable(),
	ref = $bindable(),
	variant = "field",
	fill = false,
	grows = false,
	inset = "field",
	painted = false,
	placeholder,
	tooltip,
	onkeydown,
	...rest
}: Props = $props();

function pressed(
	event: KeyboardEvent & { currentTarget: HTMLTextAreaElement },
) {
	if (!inputMethodTakes(event)) onkeydown?.(event);
}

/* What every layer of a prose area shares, so the hint and the measured copy
   break their lines where the typed text does. */
const CELL = "col-start-1 row-start-1";
const FIELD_TEXT = "font-prose text-callout leading-prose";

/* A code pane sets the face, the size and the leading for every layer it
   stacks, painted text and gutter included, so `code` inherits them. */
const VARIANTS: Record<TextAreaVariant, string> = {
	field: `text-text ${FIELD_FRAME} ${FIELD_FOCUS}`,
	bare: "bg-transparent focus:outline-hidden",
	code:
		`${CODE_INSET} text-text bg-transparent not-read-only:focus:outline-hidden ` +
		"read-only:focus-visible:outline-2 read-only:focus-visible:-outline-offset-2 read-only:focus-visible:outline-accent",
};

const RESIZES: Record<TextAreaVariant, string> = {
	field: "resize-y",
	bare: "resize-none",
	code: "resize-none",
};

const layer = $derived([
	CELL,
	AREA_INSETS[inset],
	variant === "field" ? FIELD_TEXT : null,
]);
</script>

{#snippet area()}
	<textarea
		class={[
			"block w-full min-w-0 disabled:text-text-disabled disabled:cursor-default",
			variant === "code" ? null : ["peer", layer],
			VARIANTS[variant],
			fill ? "h-full resize-none" : RESIZES[variant],
			painted ? "painted" : null,
		]}
		bind:value
		bind:this={ref}
		data-tooltip={tooltip}
		aria-placeholder={placeholder}
		onkeydown={pressed}
		{...rest}
	></textarea>
{/snippet}

{#if variant === "code"}
	{@render area()}
{:else}
	<div
		class={[
			"grid grid-cols-1 grid-rows-1 w-full min-w-0",
			fill ? "h-full" : null,
		]}
	>
		{@render area()}
		{#if placeholder && !value}
			<span
				aria-hidden="true"
				class={[
					layer,
					"overflow-hidden whitespace-pre-wrap wrap-anywhere pointer-events-none text-text-muted peer-disabled:text-text-disabled",
				]}
				>{placeholder}</span
			>
		{/if}
		{#if grows}
			<span
				aria-hidden="true"
				class={[
					layer,
					"measured invisible overflow-hidden whitespace-pre-wrap wrap-anywhere pointer-events-none",
				]}
				data-text={value}
			></span>
		{/if}
	</div>
{/if}

<style>
.measured::after {
	content: attr(data-text) " ";
}

/* Forced colors repaint `color`, so there the text fill does the hiding, and a
   selection shows its own text. */
@media (forced-colors: none) {
	.painted {
		color: transparent;
		caret-color: var(--color-text);
	}
}
@media (forced-colors: active) {
	.painted {
		-webkit-text-fill-color: transparent;
	}
	.painted::selection {
		-webkit-text-fill-color: currentColor;
	}
}
</style>
