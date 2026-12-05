<script lang="ts" module>
export type TextAreaVariant = "field" | "bare" | "code";
</script>

<script lang="ts">
import type { HTMLTextareaAttributes } from "svelte/elements";

type Props = Omit<HTMLTextareaAttributes, "class" | "style" | "value"> & {
	value?: string;
	variant?: TextAreaVariant;
	/** Takes the height of the box its caller sizes, with no resize handle. */
	fill?: boolean;
};

let {
	value = $bindable(),
	variant = "field",
	fill = false,
	...rest
}: Props = $props();

const DISABLED = "disabled:text-text-disabled disabled:cursor-default";

const VARIANTS: Record<TextAreaVariant, string> = {
	field:
		"block w-full min-w-0 px-2 py-1 text-callout leading-prose text-text bg-bg shadow-field rounded " +
		"focus-visible:outline-2 focus-visible:-outline-offset-1 focus-visible:outline-accent",
	bare: "block w-full min-w-0 bg-transparent resize-none focus:outline-hidden",
	code:
		"block w-full min-w-0 px-2 py-1 font-mono text-callout leading-code text-text bg-transparent resize-none " +
		"focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-accent",
};

const RESIZES: Record<TextAreaVariant, string | null> = {
	field: "resize-y",
	bare: null,
	code: null,
};
</script>

<textarea
	class={[
		VARIANTS[variant],
		fill ? "h-full resize-none" : RESIZES[variant],
		DISABLED,
	]}
	bind:value
	{...rest}
></textarea>
