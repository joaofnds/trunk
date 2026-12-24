<script lang="ts" module>
export type TabVariant = "strip" | "framed";
</script>

<script lang="ts">
import type { Snippet } from "svelte";
import type { HTMLButtonAttributes } from "svelte/elements";

type Framing =
	| {
			/** One segment of a TabStrip, an equal share of its track, with
			 *  a fill and frame while selected. */
			readonly variant?: "strip";
			readonly trailing?: never;
	  }
	| {
			/** The target of a tab its caller frames and paints as a grid, whose
			 *  one cell it fills. */
			readonly variant: "framed";
			/** The control laid over the tab's trailing edge, in the room the tab
			 *  keeps clear after its label: one `xs` control, beside the tab and
			 *  never inside it. */
			readonly trailing: Snippet;
	  };

type Props = Omit<HTMLButtonAttributes, "class" | "style" | "role"> &
	Framing & {
		/** Whether this is the tab its tablist has open. */
		readonly selected?: boolean;
	};

let {
	variant = "strip",
	selected = false,
	type = "button",
	tabindex,
	children,
	trailing,
	...rest
}: Props = $props();

const VARIANTS: Record<TabVariant, string> = {
	strip:
		"flex-1 p-0 rounded text-callout cursor-pointer text-text-subtle " +
		"aria-selected:bg-selected-segment aria-selected:shadow-segment " +
		"aria-selected:font-medium aria-selected:text-text-strong disabled:cursor-default " +
		"enabled:not-aria-selected:hover:text-text transition-colors motion-reduce:transition-none " +
		"focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-accent",
	framed:
		"col-start-1 row-start-1 flex items-center gap-1 pl-2 pr-1 " +
		"after:w-control-xs after:shrink-0 rounded text-left cursor-pointer " +
		"focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-accent",
};

const TRAILING =
	"trailing col-start-1 row-start-1 justify-self-end self-center flex mr-1";

const TAB_ORDER: Record<TabVariant, number | undefined> = {
	strip: undefined,
	framed: 0,
};
</script>

<!--
	One tab of a tablist. In a TabStrip it takes an equal share of the track,
	and the selected one has a lighter fill and a full frame. Framed,
	it is the whole target of a tab its caller draws, with the trailing control
	over its trailing edge as a sibling.
-->
<button
	{type}
	role="tab"
	aria-selected={selected}
	class={VARIANTS[variant]}
	tabindex={tabindex ?? TAB_ORDER[variant]}
	{...rest}
>
	{@render children?.()}
</button>
{#if trailing}
	<div class={TRAILING}> {@render trailing()} </div>
{/if}

<style>
.trailing:not(:has(:global(button))) {
	pointer-events: none;
}
</style>
