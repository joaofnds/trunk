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
export type ButtonSize = "xs" | "sm" | "base" | "md" | "lg";
</script>

<script lang="ts">
import LoaderCircle from "@lucide/svelte/icons/loader-circle";
import type { HTMLButtonAttributes } from "svelte/elements";

type Props = Omit<
	HTMLButtonAttributes,
	"class" | "style" | "title" | "aria-disabled"
> & {
	readonly size?: ButtonSize | undefined;
	/** Square, sized by its height, for a button whose only child is an icon.
	 *  It still needs an aria-label: the icon gives it no accessible name. */
	readonly icon?: boolean;
	readonly variant?: ButtonVariant;
	readonly compactHeader?: boolean;
	readonly joined?: boolean;
	readonly wrap?: boolean;
	readonly tooltip?: string | undefined;
	/** Why it cannot be pressed now, which disables it while it is given. */
	readonly disabledReason?: string | undefined;
	readonly busy?: boolean | undefined;
};

let {
	variant = "secondary",
	size = "md",
	icon = false,
	compactHeader = false,
	joined = false,
	wrap = false,
	tooltip,
	disabledReason,
	disabled = false,
	busy = false,
	type = "button",
	onclick,
	children,
	...rest
}: Props = $props();

const BASE =
	"relative inline-flex shrink-0 select-none items-center justify-center " +
	"transition-colors motion-reduce:transition-none " +
	"focus-visible:outline-2 focus-visible:outline-accent";

const FRAMES = {
	standalone: "rounded border",
	joined: "rounded-none first:rounded-l last:rounded-r",
};

const PRESSED = {
	standalone:
		"aria-pressed:bg-selected-segment aria-pressed:text-text-strong " +
		"aria-pressed:border-border-strong",
	joined: "aria-pressed:bg-selected-segment aria-pressed:text-text-strong",
};

const VARIANTS: Record<ButtonVariant, string> = {
	primary: "border-accent bg-accent text-on-accent hover:bg-accent-strong",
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

const GREYED = {
	ghost: "border-transparent bg-transparent text-text-disabled",
	framed: "border-border bg-muted-bg text-text-disabled",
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
const reasonId = $props.id();
const explained = $derived(disabledReason !== undefined);
const off = $derived(disabled || explained);
const frame = $derived(joined ? "joined" : "standalone");
const paint = $derived.by(() => {
	if (!off) return [VARIANTS[variant], PRESSED[frame]];

	return GREYED[variant === "ghost" ? "ghost" : "framed"];
});
const cursor = $derived.by(() => {
	if (busy) return "cursor-progress";

	return off ? "cursor-default" : "cursor-pointer";
});

/* The platform takes the focus and the pointer from an element with its own
   `disabled`, so the attribute is never set, and a press, a form's submit
   included, is refused here. */
function press(event: MouseEvent & { currentTarget: HTMLButtonElement }) {
	if (busy || off) {
		event.preventDefault();
		return;
	}

	onclick?.(event);
}
</script>

<button
	{type}
	class={[
		BASE,
		compactHeader
			? "compact-header focus-visible:outline-offset-0"
			: "focus-visible:outline-offset-1",
		FRAMES[frame],
		paint,
		variant === "primary" ? "font-medium" : null,
		joined ? null : HEIGHTS[size][wrapsText ? "wrapping" : "fixed"],
		wrapsText
			? "max-w-full whitespace-normal wrap-anywhere"
			: "whitespace-nowrap",
		icon ? ICON_WIDTHS[size] : SIZES[size],
		cursor,
	]}
	data-tooltip={disabledReason ?? tooltip}
	aria-busy={busy || undefined}
	aria-disabled={busy || off || undefined}
	{...rest}
	aria-describedby={explained ? reasonId : rest["aria-describedby"]}
	onclick={press}
>
	{#if busy}
		<LoaderCircle size={14} class="shrink-0 animate-spin" />
	{/if}
	{#if !(busy && icon)}
		{@render children?.()}
	{/if}
	{#if explained}
		<span id={reasonId} hidden>{disabledReason}</span>
	{/if}
</button>

<style>
.compact-header {
	--color-hover: var(--color-selected-row-key);
}
</style>
