<script lang="ts" module>
export type PopoverVariant = "menu" | "panel" | "bar";
</script>

<script lang="ts">
import type { Snippet } from "svelte";
import type { HTMLAttributes } from "svelte/elements";

type Props = Omit<HTMLAttributes<HTMLDivElement>, "class" | "style"> & {
	/** `menu` (the default) holds a list of items that run to its sides,
	 *  `panel` pads what it holds all round and stacks it, and `bar` floats on
	 *  the content it acts on and lays what it holds in a row. */
	variant?: PopoverVariant;
	children: Snippet;
};

let { variant = "menu", children, ...rest }: Props = $props();

const SURFACE = "rounded border border-border bg-surface-raised text-text";
const VARIANTS: Record<PopoverVariant, string> = {
	menu: "py-1 shadow-lg",
	panel: "flex flex-col gap-3 p-4 shadow-lg",
	// A bar sits lower than what opens over the app.
	bar: "popover-bar flex items-center shadow-md",
};
</script>

<!-- The surface of what opens over the app. Its caller places it. -->
<div class={[SURFACE, VARIANTS[variant]]} {...rest}>{@render children()}</div>

<style>
/* A bar is the frame of a field it holds, so its edge steps up while the field
   has the focus, as a field's own frame does. */
.popover-bar:has(:global(input:focus)) {
	border-color: var(--color-border-control);
}
</style>
