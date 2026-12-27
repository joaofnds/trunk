<script lang="ts" module>
type ListOptionLayout = "row" | "stack";
type ListOptionHighlight = "selection" | "hover";
</script>

<script lang="ts">
import type { HTMLButtonAttributes } from "svelte/elements";

interface Shared
	extends Omit<
		HTMLButtonAttributes,
		"class" | "style" | "title" | "role" | "aria-selected"
	> {
	readonly layout?: ListOptionLayout;
}

interface Option extends Shared {
	readonly role?: "option";
	readonly selected?: boolean;
	readonly highlight?: ListOptionHighlight;
}

interface MenuItem extends Shared {
	readonly role: "menuitem";
	readonly selected?: never;
	readonly highlight?: never;
}

type Props = Option | MenuItem;

const {
	role = "option",
	selected,
	layout = "row",
	highlight = "selection",
	type = "button",
	tabindex,
	children,
	...rest
}: Props = $props();

const BASE =
	"flex w-full cursor-pointer text-left text-text py-2 px-3 " +
	"focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-accent";

const LAYOUTS: Record<ListOptionLayout, string> = {
	row: "items-center gap-2",
	stack: "flex-col gap-1",
};

const HIGHLIGHTS: Record<ListOptionHighlight, string> = {
	selection: "aria-selected:bg-selected-row",
	hover: "aria-selected:bg-hover",
};

const STOPS = { option: -1, menuitem: 0 };

const MENU_ITEM = "hover:bg-hover hover:text-text-strong";
</script>

{#if role === "option"}
	<button
		{type}
		tabindex={tabindex ?? STOPS[role]}
		role="option"
		aria-selected={selected}
		class={[BASE, LAYOUTS[layout], HIGHLIGHTS[highlight]]}
		{...rest}
	>
		{@render children?.()}
	</button>
{:else}
	<button
		{type}
		tabindex={tabindex ?? STOPS[role]}
		role="menuitem"
		class={[BASE, LAYOUTS[layout], MENU_ITEM]}
		{...rest}
	>
		{@render children?.()}
	</button>
{/if}
