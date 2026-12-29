<script lang="ts">
import { setLucideProps } from "@lucide/svelte/context";
import type { HTMLButtonAttributes } from "svelte/elements";
import { CONTROL_GLYPH } from "./glyph-sizes.js";

interface Props
	extends Omit<HTMLButtonAttributes, "class" | "style" | "title"> {
	readonly tooltip?: string | undefined;
}

const {
	type = "button",
	tabindex = 0,
	tooltip,
	children,
	...rest
}: Props = $props();

setLucideProps({ size: CONTROL_GLYPH });

const BASE = "inline-flex shrink-0 rounded cursor-pointer select-none";

const FOCUS =
	"focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-accent";
</script>

<!--
	`data-gutter-grip` is what the view's row selects to tint itself under a
	hovered grip.
-->
<button
	{type}
	{tabindex}
	class={[BASE, FOCUS]}
	data-gutter-grip
	data-tooltip={tooltip}
	{...rest}
>
	{@render children?.()}
</button>
