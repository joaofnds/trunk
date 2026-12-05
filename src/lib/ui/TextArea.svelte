<script lang="ts" module>
export type TextAreaVariant = "field" | "bare" | "code";

/** The inset a code area keeps from its edges. A caller that paints the area's
 *  text lays it at this inset, so the caret sits on the painted glyphs. */
export const CODE_INSET = "px-2 py-1";
</script>

<script lang="ts">
import type { HTMLTextareaAttributes } from "svelte/elements";

type Shared = Omit<HTMLTextareaAttributes, "class" | "style" | "value"> & {
	value?: string;
	ref?: HTMLTextAreaElement | null;
	/** Takes the height of the box its caller sizes, with no resize handle. */
	fill?: boolean;
};

type Code = Shared & {
	variant: "code";
	/** The caller paints the text under the area, so the area shows only its
	 *  caret and its selection. */
	painted?: boolean;
};

type Prose = Shared & {
	variant?: "field" | "bare";
	painted?: never;
};

type Props = Code | Prose;

let {
	value = $bindable(),
	ref = $bindable(),
	variant = "field",
	fill = false,
	painted = false,
	...rest
}: Props = $props();

const DISABLED =
	"disabled:text-text-disabled disabled:placeholder:text-text-disabled disabled:cursor-default";

/* A code pane sets the face, the size and the leading for every layer it
   stacks, painted text and gutter included, so `code` inherits them. */
const VARIANTS: Record<TextAreaVariant, string> = {
	field:
		"block w-full min-w-0 px-2 py-1 text-callout leading-prose text-text bg-bg shadow-field rounded " +
		"focus:shadow-field-focus not-read-only:focus:outline-hidden " +
		"read-only:focus-visible:outline-2 read-only:focus-visible:-outline-offset-1 read-only:focus-visible:outline-accent",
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
		DISABLED,
		painted ? "painted" : null,
	]}
	bind:value
	bind:this={ref}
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
