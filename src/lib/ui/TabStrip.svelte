<script lang="ts">
import type { HTMLAttributes } from "svelte/elements";

type Props = Omit<HTMLAttributes<HTMLDivElement>, "class" | "style" | "role">;

const { children, ...rest }: Props = $props();

const BASE =
	"flex h-control shrink-0 rounded border-2 border-transparent bg-bg " +
	"outline-1 -outline-offset-1 outline-border";
</script>

<!--
	The sunken track a set of Tabs sits on, a control tall. Its transparent
	border insets the tabs from its edge over its own fill, and its frame is an
	outline drawn over that border, so the selected tab's raised fill never
	touches it.
-->
<div role="tablist" class={BASE} {...rest}> {@render children?.()} </div>

<style>
[role="tablist"] {
	--color-selected-segment: color-mix(
		in oklch,
		var(--color-text-strong) 7%,
		transparent
	);
	--shadow-segment: var(--shadow-field-focus);
}
</style>
