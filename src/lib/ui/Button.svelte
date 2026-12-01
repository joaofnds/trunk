<script lang="ts" module>
export type ButtonVariant =
	| "primary"
	| "secondary"
	| "ghost"
	| "accent"
	| "danger"
	| "success"
	| "warning"
	| "incoming";
/** `xs` sets its text in the small step, whose 14px line fills the 16px frame
 *  inside its border with nothing to split. */
export type ButtonSize = "xs" | "sm" | "base" | "md" | "lg";
</script>

<script lang="ts">
import type { HTMLButtonAttributes } from "svelte/elements";
import { tooltip as attachTooltip } from "../tooltip.js";

type Props = Omit<HTMLButtonAttributes, "class" | "style"> & {
	size?: ButtonSize;
	/** Square, sized by its height, for a button whose only child is an icon.
	 *  It still needs an aria-label: the icon gives it no accessible name. */
	icon?: boolean;
	variant?: ButtonVariant;
	/** Inside a ButtonGroup, which draws the one frame around all of its
	 *  buttons and sets their height; the button keeps only its end corners. */
	joined?: boolean;
	/** Lets a standalone text label wrap and the button grow with it. */
	wrap?: boolean;
	/** The visual tooltip from `$lib/tooltip`, under the trigger after its delay. */
	tooltip?: string;
};

let {
	variant = "secondary",
	size = "md",
	icon = false,
	joined = false,
	wrap = false,
	tooltip,
	type = "button",
	children,
	...rest
}: Props = $props();

const BASE =
	"relative inline-flex shrink-0 select-none items-center justify-center cursor-pointer " +
	"transition-colors motion-reduce:transition-none " +
	"disabled:pointer-events-none disabled:opacity-50 " +
	"focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-accent " +
	"aria-pressed:border-accent-border aria-pressed:bg-accent-bg aria-pressed:text-accent " +
	"aria-pressed:hover:text-accent-strong";

const FRAMES = {
	standalone: "rounded border",
	joined: "rounded-none first:rounded-l last:rounded-r",
};

const VARIANTS: Record<ButtonVariant, string> = {
	primary:
		"border-accent bg-accent font-medium text-on-accent hover:bg-accent-strong",
	secondary: "border-border bg-transparent text-text hover:bg-hover",
	ghost:
		"border-transparent bg-transparent text-text-muted hover:bg-hover hover:text-text",
	accent: "border-accent-border bg-accent-bg text-accent",
	danger: "border-danger-border bg-danger-bg text-danger",
	success: "border-success-border bg-success-bg text-success",
	warning: "border-warning-border bg-warning-bg text-warning",
	incoming:
		"border-merge-incoming-border bg-merge-incoming-bg text-merge-incoming",
};

const HEIGHTS: Record<ButtonSize, { fixed: string; wrapping: string }> = {
	xs: { fixed: "h-control-xs", wrapping: "min-h-control-xs" },
	sm: { fixed: "h-control-sm", wrapping: "min-h-control-sm" },
	base: { fixed: "h-control-base", wrapping: "min-h-control-base" },
	md: { fixed: "h-control", wrapping: "min-h-control" },
	lg: { fixed: "h-control-lg", wrapping: "min-h-control-lg" },
};

const SIZES: Record<ButtonSize, string> = {
	xs: "gap-1 px-2 text-small",
	sm: "gap-1 px-2 text-small",
	base: "gap-1 px-3 text-callout",
	md: "gap-1 px-3 text-callout",
	lg: "gap-2 px-4 text-body",
};

const ICON_WIDTHS: Record<ButtonSize, string> = {
	xs: "w-control-xs",
	sm: "w-control-sm",
	base: "w-control-base",
	md: "w-control",
	lg: "w-control-lg",
};

const wrapsText = $derived(wrap && !icon && !joined);

function optionalTooltip(node: HTMLElement, text: string | undefined) {
	if (text === undefined) return;
	return attachTooltip(node, text);
}
</script>

<button
	{type}
	class={[
		BASE,
		joined ? FRAMES.joined : FRAMES.standalone,
		VARIANTS[variant],
		joined ? null : HEIGHTS[size][wrapsText ? "wrapping" : "fixed"],
		wrapsText
			? "max-w-full whitespace-normal wrap-anywhere"
			: "whitespace-nowrap",
		icon ? ICON_WIDTHS[size] : SIZES[size],
	]}
	use:optionalTooltip={tooltip}
	{...rest}
>
	{@render children?.()}
</button>
