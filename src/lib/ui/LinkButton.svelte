<script lang="ts" module>
type LinkButtonTone = "inherit" | "muted" | "accent" | "danger";
</script>

<script lang="ts">
import type { HTMLButtonAttributes } from "svelte/elements";

interface Props
	extends Omit<HTMLButtonAttributes, "class" | "style" | "title"> {
	tone?: LinkButtonTone;
	mono?: boolean;
	truncate?: boolean;
	tooltip?: string;
}

let {
	tone = "inherit",
	mono = false,
	truncate = false,
	tooltip,
	type = "button",
	children,
	...rest
}: Props = $props();

const BASE =
	"cursor-pointer text-left hover:underline focus-visible:underline " +
	"focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-accent " +
	"disabled:pointer-events-none disabled:text-text-disabled";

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
	class={[
		BASE,
		TONES[tone],
		mono ? FACES.mono : null,
		truncate ? SHAPES.truncate : null,
	]}
	data-tooltip={tooltip}
	{...rest}
>
	{@render children?.()}
</button>
