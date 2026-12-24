<script lang="ts">
import type { Snippet } from "svelte";
import type { ButtonSize } from "./Button.svelte";

interface Props {
	/** The size its joined buttons are set in, whose height they give up to it. */
	size?: ButtonSize | undefined;
	children: Snippet;
}

let { size = "md", children }: Props = $props();

const BASE =
	"inline-flex min-w-auto shrink-0 items-stretch rounded ring-1 ring-inset divide-x " +
	"ring-border divide-border";

const HEIGHTS: Record<ButtonSize, string> = {
	xs: "h-control-xs",
	sm: "h-control-sm",
	base: "h-control-base",
	md: "h-control",
	lg: "h-control-lg",
};
</script>

<!--
	One frame around joined buttons (`<Button joined>`), as a ring rather than a
	border so the buttons keep the height their token declares.
-->
<fieldset class="{BASE} {HEIGHTS[size]}"> {@render children()} </fieldset>
