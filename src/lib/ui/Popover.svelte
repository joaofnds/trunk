<script lang="ts" module>
export type PopoverVariant = "menu" | "panel";
</script>

<script lang="ts">
import type { Snippet } from "svelte";
import type { HTMLAttributes } from "svelte/elements";

type Props = Omit<HTMLAttributes<HTMLDivElement>, "class" | "style"> & {
	/** `menu` (the default) holds a list of items that run to its sides, and
	 *  `panel` pads what it holds all round and stacks it. */
	variant?: PopoverVariant;
	children: Snippet;
};

let { variant = "menu", children, ...rest }: Props = $props();

const SURFACE =
	"rounded border border-border bg-surface-raised text-text shadow-lg";
const VARIANTS: Record<PopoverVariant, string> = {
	menu: "py-1",
	panel: "flex flex-col gap-3 p-4",
};
</script>

<!-- The surface of what opens over the app. Its caller places it. -->
<div class={[SURFACE, VARIANTS[variant]]} {...rest}>{@render children()}</div>
