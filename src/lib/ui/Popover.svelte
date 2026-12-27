<script lang="ts" module>
export type PopoverVariant = "menu" | "panel" | "bar";
</script>

<script lang="ts">
import type { Snippet } from "svelte";
import type { HTMLAttributes } from "svelte/elements";

type Props = Omit<
	HTMLAttributes<HTMLDivElement>,
	"class" | "style" | "title"
> & {
	readonly variant?: PopoverVariant | undefined;
	readonly children: Snippet;
};

const { variant = "menu", children, ...rest }: Props = $props();

const SURFACE = "rounded border border-border bg-surface-raised text-text";
const VARIANTS: Record<PopoverVariant, string> = {
	menu: "animate-appear py-1 shadow-lg",
	panel:
		"animate-appear flex min-h-0 flex-col gap-3 overflow-y-auto p-4 shadow-lg",
	bar: "popover-bar flex items-center shadow-md",
};
</script>

<div class={[SURFACE, VARIANTS[variant]]} {...rest}>{@render children()}</div>

<style>
.popover-bar:has(:global(input:focus)) {
	border-color: var(--color-border-control);
}
</style>
