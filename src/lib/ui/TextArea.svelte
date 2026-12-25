<script lang="ts" module>
type TextAreaVariant = "field" | "bare" | "code";

/** The inset a code area keeps from its edges. A caller that paints the area's
 *  text lays it at this inset, so the caret sits on the painted glyphs. */
export const CODE_INSET = "px-2 py-1";
</script>

<script lang="ts">
import type { HTMLTextareaAttributes } from "svelte/elements";
import { inputMethodTakes } from "../keyboard.js";
import { FIELD_DISABLED, FIELD_FOCUS, FIELD_FRAME } from "./TextField.svelte";

type Shared = Omit<HTMLTextareaAttributes, "class" | "style" | "value"> & {
	readonly value?: string;
	readonly ref?: HTMLTextAreaElement | null | undefined;
	/** Takes the height of the box its caller sizes, with no resize handle. */
	readonly fill?: boolean;
};

type Code = Shared & {
	readonly variant: "code";
	/** The caller paints the text under the area, so the area shows only its
	 *  caret and its selection. */
	readonly painted?: boolean;
};

type Prose = Shared & {
	readonly variant?: "field" | "bare";
	readonly painted?: never;
};

type Props = Code | Prose;

let {
	value = $bindable(),
	ref = $bindable(),
	variant = "field",
	fill = false,
	painted = false,
	onkeydown,
	...rest
}: Props = $props();

function pressed(
	event: KeyboardEvent & { currentTarget: HTMLTextAreaElement },
) {
	if (!inputMethodTakes(event)) onkeydown?.(event);
}

/* A code pane sets the face, the size and the leading for every layer it
   stacks, painted text and gutter included, so `code` inherits them. */
const VARIANTS: Record<TextAreaVariant, string> = {
	field: `block w-full min-w-0 px-2 py-1 font-prose text-callout leading-prose text-text ${FIELD_FRAME} ${FIELD_FOCUS}`,
	bare: "block w-full min-w-0 bg-transparent focus:outline-hidden",
	code:
		`block w-full min-w-0 ${CODE_INSET} text-text bg-transparent not-read-only:focus:outline-hidden ` +
		"read-only:focus-visible:outline-2 read-only:focus-visible:-outline-offset-2 read-only:focus-visible:outline-accent",
};

const RESIZES: Record<TextAreaVariant, string> = {
	field: "resize-y",
	bare: "resize-none",
	code: "resize-none",
};
const FILL = "h-full resize-none";
</script>

<textarea
	class={[
		VARIANTS[variant],
		fill ? FILL : RESIZES[variant],
		FIELD_DISABLED,
		painted ? "painted" : null,
	]}
	bind:value
	bind:this={ref}
	onkeydown={pressed}
	{...rest}
></textarea>

<style>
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
