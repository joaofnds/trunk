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
import LoaderCircle from "@lucide/svelte/icons/loader-circle";
import type { HTMLButtonAttributes } from "svelte/elements";
import { tooltip as attachTooltip } from "../tooltip.js";

type Props = Omit<HTMLButtonAttributes, "class" | "style"> & {
	readonly size?: ButtonSize;
	/** Square, sized by its height, for a button whose only child is an icon.
	 *  It still needs an aria-label: the icon gives it no accessible name. */
	readonly icon?: boolean;
	readonly variant?: ButtonVariant;
	/** Fits the focus ring and steps up the hover fill inside a compact header group. */
	readonly compactHeader?: boolean;
	/** Inside a ButtonGroup, which draws the one frame around all of its
	 *  buttons and sets their height; the button keeps only its end corners. */
	readonly joined?: boolean;
	/** Lets a standalone text label wrap and the button grow with it. */
	readonly wrap?: boolean;
	/** The visual tooltip from `src/lib/tooltip.ts`, under the trigger after its delay. */
	readonly tooltip?: string;
	/** Its action is under way: it keeps its look, turns the app's spinner in
	 *  place of its glyph, or before its label, and ignores presses. */
	readonly busy?: boolean;
};

let {
	variant = "secondary",
	size = "md",
	icon = false,
	compactHeader = false,
	joined = false,
	wrap = false,
	tooltip,
	busy = false,
	"aria-disabled": ariaDisabled,
	type = "button",
	onclick,
	children,
	...rest
}: Props = $props();

const BASE =
	"relative inline-flex shrink-0 select-none items-center justify-center " +
	"transition-colors motion-reduce:transition-none " +
	"disabled:pointer-events-none disabled:text-text-disabled " +
	"focus-visible:outline-2 focus-visible:outline-accent " +
	"enabled:aria-pressed:bg-selected-segment enabled:aria-pressed:text-text-strong";

const GREYED = "disabled:bg-muted-bg disabled:border-border";

/* A joined button's border is the seam its group divides with, so a pressed
   one keeps that seam and steps up only its fill. */
const FRAMES = {
	standalone: "rounded border enabled:aria-pressed:border-border-strong",
	joined: "rounded-none first:rounded-l last:rounded-r",
};

const VARIANTS: Record<ButtonVariant, string> = {
	primary:
		"border-accent bg-accent font-medium text-on-accent hover:bg-accent-strong",
	secondary: "border-border bg-transparent text-text hover:bg-hover",
	ghost:
		"border-transparent bg-transparent text-text-muted hover:bg-hover hover:text-text active:bg-selected-segment",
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
const unavailable = $derived(ariaDisabled === true || ariaDisabled === "true");
const cursor = $derived.by(() => {
	if (busy) return "cursor-progress";

	return unavailable ? "cursor-default" : "cursor-pointer";
});
const unavailablePaint = {
	ghost: "border-transparent bg-transparent text-text-disabled",
	framed: "border-border bg-muted-bg text-text-disabled",
};

/* A busy button stays enabled so it keeps its look and its focus, and a press
   on it, a form's submit included, does nothing. */
function press(event: MouseEvent & { currentTarget: HTMLButtonElement }) {
	if (busy || unavailable) {
		event.preventDefault();
		return;
	}

	onclick?.(event);
}

function optionalTooltip(node: HTMLElement, text: string | undefined) {
	if (text === undefined) return;
	return attachTooltip(node, text);
}
</script>

<button
	{type}
	class={[
		BASE,
		compactHeader
			? "compact-header focus-visible:outline-offset-0"
			: "focus-visible:outline-offset-1",
		joined ? FRAMES.joined : FRAMES.standalone,
		unavailable
			? unavailablePaint[variant === "ghost" ? "ghost" : "framed"]
			: VARIANTS[variant],
		variant === "ghost" ? null : GREYED,
		joined ? null : HEIGHTS[size][wrapsText ? "wrapping" : "fixed"],
		wrapsText
			? "max-w-full whitespace-normal wrap-anywhere"
			: "whitespace-nowrap",
		icon ? ICON_WIDTHS[size] : SIZES[size],
		cursor,
	]}
	use:optionalTooltip={tooltip}
	aria-busy={busy || undefined}
	aria-disabled={busy || ariaDisabled}
	{...rest}
	onclick={press}
>
	{#if busy}
		<LoaderCircle size={14} class="shrink-0 animate-spin" />
	{/if}
	{#if !(busy && icon)}
		{@render children?.()}
	{/if}
</button>

<style>
.compact-header {
	--color-hover: var(--color-selected-row-key);
}
</style>
