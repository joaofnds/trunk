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
import { setLucideProps } from "@lucide/svelte/context";
import LoaderCircle from "@lucide/svelte/icons/loader-circle";
import type { HTMLButtonAttributes } from "svelte/elements";
import { CONTROL_GLYPH } from "./glyph-sizes.js";
import { refusePress } from "./refuse-press.js";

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
	/** Off only until other work ends, so it greys late and `disabled` at once. */
	readonly held?: boolean | undefined;
};

const {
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
	held = false,
	type = "button",
	tabindex = 0,
	onclick,
	children,
	...rest
}: Props = $props();

setLucideProps({ size: CONTROL_GLYPH });

const BASE =
	"relative inline-flex shrink-0 select-none items-center justify-center " +
	"transition-colors active:transition-none motion-reduce:transition-none " +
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
	primary: "border-transparent bg-accent text-on-accent",
	secondary: "border-border bg-transparent text-text",
	ghost: "border-transparent bg-transparent text-text-muted",
	accent: "border-accent-border bg-accent-bg text-accent",
	danger: "border-danger-border bg-danger-bg text-danger",
	success: "border-success-border bg-success-bg text-success",
	warning: "border-warning-border bg-warning-bg text-warning",
	incoming:
		"border-merge-incoming-border bg-merge-incoming-bg text-merge-incoming",
};

const REACTIONS: Record<ButtonVariant, string> = {
	primary: "hover:bg-accent-strong active:bg-accent-pressed",
	secondary: "hover:bg-hover active:bg-selected-segment",
	ghost: "hover:bg-hover hover:text-text active:bg-selected-segment",
	accent: "hover:bg-accent-bg-hover active:bg-accent-bg-pressed",
	danger: "hover:bg-danger-bg-hover active:bg-danger-bg-pressed",
	success: "hover:bg-success-bg-hover active:bg-success-bg-pressed",
	warning: "hover:bg-warning-bg-hover active:bg-warning-bg-pressed",
	incoming:
		"hover:bg-merge-incoming-bg-hover active:bg-merge-incoming-bg-pressed",
};

const GREYED = {
	ghost: "border-transparent bg-transparent text-text-disabled",
	framed: "border-border bg-muted-bg text-text-disabled",
};

const GREYED_LATE = {
	ghost: "animate-grey-late",
	framed: "animate-grey-framed-late",
};

const HEIGHTS: Record<ButtonSize, { fixed: string; wrapping: string }> = {
	xs: { fixed: "h-control-xs", wrapping: "min-h-control-xs" },
	sm: { fixed: "h-control-sm", wrapping: "min-h-control-sm" },
	base: { fixed: "h-control-base", wrapping: "min-h-control-base" },
	md: { fixed: "h-control", wrapping: "min-h-control" },
	lg: { fixed: "h-control-lg", wrapping: "min-h-control-lg" },
};

const SIZES: Record<ButtonSize, string> = {
	xs: "px-2 text-small",
	sm: "px-2 text-small",
	base: "px-3 text-callout",
	md: "px-3 text-callout",
	lg: "px-4 text-body",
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
const refuses = $derived(busy || held || off);
const frame = $derived(joined ? "joined" : "standalone");
const grey = $derived(variant === "ghost" ? "ghost" : "framed");
const paint = $derived.by(() => {
	if (off) return GREYED[grey];

	return [
		VARIANTS[variant],
		busy ? null : REACTIONS[variant],
		PRESSED[frame],
		held && !busy ? GREYED_LATE[grey] : null,
	];
});
const cursor = $derived.by(() => {
	if (busy || (held && !off)) return "cursor-progress";

	return off ? "cursor-default" : "cursor-pointer";
});
</script>

<button
	{type}
	{tabindex}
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
	aria-disabled={refuses || undefined}
	{...rest}
	aria-describedby={explained ? reasonId : rest["aria-describedby"]}
	onclick={refuses ? refusePress : onclick}
>
	<span
		class={[
			"inline-flex min-w-0 items-center justify-center",
			size === "lg" ? "gap-2" : "gap-1",
			busy && "animate-leave-late",
		]}
	>
		{@render children?.()}
	</span>
	{#if busy}
		<span
			class="absolute inset-0 flex animate-appear-late items-center justify-center"
		>
			<LoaderCircle size={CONTROL_GLYPH} class="animate-spin" />
		</span>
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
