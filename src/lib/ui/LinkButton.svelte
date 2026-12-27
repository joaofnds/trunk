<script lang="ts" module>
type LinkButtonTone = "inherit" | "muted" | "accent" | "danger";
</script>

<script lang="ts">
import type { HTMLButtonAttributes } from "svelte/elements";
import { refusePress } from "./refuse-press.js";

interface Props
	extends Omit<
		HTMLButtonAttributes,
		"class" | "style" | "title" | "aria-disabled"
	> {
	tone?: LinkButtonTone;
	mono?: boolean;
	truncate?: boolean;
	tooltip?: string;
}

const {
	tone = "inherit",
	mono = false,
	truncate = false,
	tooltip,
	disabled = false,
	type = "button",
	tabindex = 0,
	onclick,
	children,
	...rest
}: Props = $props();

const BASE =
	"text-left focus-visible:outline-2 focus-visible:outline-offset-1 " +
	"focus-visible:outline-accent";

const LIVE = "cursor-pointer hover:underline focus-visible:underline";

const GREYED = "cursor-default text-text-disabled";

const TONES: Record<LinkButtonTone, string> = {
	inherit: "text-inherit hover:text-text-strong focus-visible:text-text-strong",
	muted:
		"text-text-muted hover:text-text-strong focus-visible:text-text-strong",
	accent: "text-accent",
	danger: "text-danger",
};

const FACES = { mono: "font-mono" };

const SHAPES = { truncate: "block w-full truncate" };
</script>

<button
	{type}
	{tabindex}
	class={[
		BASE,
		disabled ? GREYED : [LIVE, TONES[tone]],
		mono ? FACES.mono : null,
		truncate ? SHAPES.truncate : null,
	]}
	data-tooltip={tooltip}
	aria-disabled={disabled || undefined}
	{...rest}
	onclick={disabled ? refusePress : onclick}
>
	{@render children?.()}
</button>
