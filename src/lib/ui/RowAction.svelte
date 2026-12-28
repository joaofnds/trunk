<script lang="ts" module>
export type RowActionTone =
	| "subtle"
	| "muted"
	| "text"
	| "success"
	| "warning"
	| "danger"
	| "destructive";
type RowActionSize = "target" | "compact";
</script>

<script lang="ts">
import { setLucideProps } from "@lucide/svelte/context";
import type { HTMLButtonAttributes } from "svelte/elements";
import { CONTROL_GLYPH } from "./glyph-sizes.js";
import { refusePress } from "./refuse-press.js";

interface Props
	extends Omit<
		HTMLButtonAttributes,
		"class" | "style" | "title" | "aria-busy" | "aria-disabled"
	> {
	tone?: RowActionTone;
	size?: RowActionSize;
	busy?: boolean;
	/** Off only until other work ends, so it greys late and `disabled` at once. */
	held?: boolean;
	tooltip?: string;
}

const {
	tone = "subtle",
	size = "target",
	busy = false,
	held = false,
	tooltip,
	disabled = false,
	type = "button",
	tabindex = 0,
	onclick,
	children,
	...rest
}: Props = $props();

setLucideProps({ size: CONTROL_GLYPH });

const BASE =
	"inline-flex shrink-0 items-center justify-center bg-transparent " +
	"focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-accent";

const TONES: Record<RowActionTone, string> = {
	subtle: "text-text-subtle hover:text-text",
	muted: "text-text-muted hover:text-text",
	text: "text-text hover:text-text-strong",
	success: "text-success",
	warning: "text-warning",
	danger: "text-danger",
	destructive: "text-text-subtle hover:text-danger focus-visible:text-danger",
};

const GREYED = "cursor-default text-text-disabled";

const SIZES: Record<RowActionSize, string> = {
	target: "min-w-target min-h-target",
	compact: "px-1 leading-none",
};

const refuses = $derived(busy || held || disabled);
const paint = $derived.by(() => {
	if (disabled) return GREYED;

	return [
		busy || held ? "cursor-progress" : "cursor-pointer",
		TONES[tone],
		held && !busy ? "animate-grey-late" : null,
	];
});
</script>

<!--
	An icon-only action on a row or a section header: the eye that hides a
	ref, the plus that stages a file. It draws no frame and no fill, so the
	glyph is the whole control, and its caller gives it an aria-label.
-->
<button
	{type}
	{tabindex}
	class={[BASE, paint, SIZES[size]]}
	data-tooltip={tooltip}
	aria-busy={busy || undefined}
	aria-disabled={refuses || undefined}
	{...rest}
	onclick={refuses ? refusePress : onclick}
>
	{@render children?.()}
</button>
