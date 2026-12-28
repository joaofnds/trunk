<script lang="ts" module>
export type RowVariant =
	| "inset"
	| "flush"
	| "header"
	| "band"
	| "entry"
	| "title"
	| "divider"
	| "fill"
	| "item"
	| "parent";
export type RowRole = "option" | "treeitem";
export type RowTone = "plain" | "muted" | "current";
export type RowReveal = "hover" | "pointer" | "fade" | "always";
type RowActionsLine = "label" | "detail";
</script>

<script lang="ts">
import type { Snippet } from "svelte";
import type { HTMLButtonAttributes } from "svelte/elements";

interface Props
	extends Omit<
		HTMLButtonAttributes,
		"class" | "style" | "role" | "title" | "aria-busy"
	> {
	"aria-description"?: string | undefined;
	variant?: RowVariant;
	/** Whether a `divider` starts its list right under a bar, whose own line
	 *  already parts the two. */
	first?: boolean;
	role?: RowRole;
	/** Whether the list's cursor is on it, which paints it in the selected-row
	 *  color under the pointer too. Leave unset outside a listbox or a tree. */
	selected?: boolean;
	indent?: string;
	tone?: RowTone;
	busy?: boolean;
	actions?: Snippet | undefined;
	wrapActions?: boolean;
	detail?: Snippet;
	actionsLine?: RowActionsLine;
	reveal?: RowReveal;
	/** Holds the width of actions that are not shown, so nothing in the label
	 *  moves as they appear. */
	keepsActionRoom?: boolean;
	hover?: boolean;
	tooltip?: string;
}

const {
	variant = "inset",
	first = false,
	role,
	selected,
	indent,
	tone = "plain",
	busy = false,
	actions,
	wrapActions = false,
	detail,
	actionsLine = "label",
	reveal = "hover",
	keepsActionRoom = false,
	hover = true,
	tooltip,
	type = "button",
	tabindex,
	children,
	...rest
}: Props = $props();

/** A list is one Tab stop and holds the focus for its entries. */
const stop = $derived(tabindex ?? (role ? -1 : 0));

const CONTAINER = "row group shrink-0";

const SHAPES: Record<RowVariant, string> = {
	inset: "h-row mx-2 rounded text-callout",
	flush: "h-row text-callout",
	header: "h-bar",
	band: "h-bar shadow-hairline",
	entry: "rounded",
	title: "size-full bg-surface shadow-hairline text-callout select-none",
	divider: "size-full bg-surface text-small",
	fill: "size-full",
	item: "h-row text-callout",
	parent: "h-row text-callout",
};

const HOVERS: Record<RowVariant, string> = {
	inset: "hover:bg-hover",
	flush: "hover:bg-hover",
	header: "",
	band: "",
	entry: "hover:bg-hover",
	title: "",
	divider: "",
	fill: "",
	item: "hover:bg-hover",
	parent: "hover:bg-hover",
};

const TONES: Record<RowTone, string> = {
	plain: "text-text",
	muted: "text-text-muted",
	current: "row-current text-text-strong font-semibold",
};

const WEIGHTS: Record<RowVariant, string> = {
	inset: "font-regular",
	flush: "font-regular",
	header: "font-regular",
	band: "font-regular",
	entry: "font-regular",
	title: "font-medium",
	divider: "font-regular",
	fill: "font-regular",
	item: "font-regular",
	parent: "font-regular",
};

const SELECTED = "bg-selected-row";

const PRIMARY =
	"col-start-1 col-span-2 row-start-1 grid grid-cols-subgrid text-left " +
	"focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-accent";

const STACKED = "row-span-2 grid-rows-subgrid";

const STACKED_LEAD = "self-start pl-3 pt-2";

const STACKED_TRAIL = "self-start pr-1 pt-2";

const DETAIL = "row-start-2 flex items-center min-w-0 pl-3 pr-2 pt-1 pb-2";

const LABEL_SPANS: Record<RowActionsLine, string> = {
	label: "",
	detail: "col-span-2 pr-3",
};

const DETAIL_SPANS: Record<RowActionsLine, string> = {
	label: "col-span-2",
	detail: "",
};

const POINTERS: Record<RowVariant, string> = {
	inset: "rounded cursor-pointer overflow-hidden",
	flush: "cursor-default",
	header: "cursor-pointer",
	band: "cursor-pointer",
	entry: "rounded cursor-pointer",
	title: "cursor-pointer",
	divider: "cursor-pointer",
	fill: "cursor-pointer",
	item: "cursor-pointer",
	parent: "cursor-pointer",
};

const CONTENT = "flex items-center min-w-0";

const LEADS: Record<RowVariant, string> = {
	inset: "pl-2",
	flush: "pl-3 gap-2",
	header: "pl-3",
	band: "pl-2",
	entry: "pl-3 py-2",
	title: "px-2 gap-1",
	divider: "px-2 gap-1",
	fill: "",
	item: "gap-2",
	parent: "gap-1",
};

const ACTIONS = "col-start-2 flex items-center pointer-events-none";

const ACTION_LINES: Record<RowActionsLine, string> = {
	label: "row-start-1",
	detail: "row-start-2 pt-1 pb-2 pr-3",
};

const TRAILS: Record<RowVariant, string> = {
	inset: "min-w-2",
	flush: "pr-2",
	header: "pr-2",
	band: "pr-2",
	entry: "pr-3 py-2",
	title: "",
	divider: "pr-2",
	fill: "",
	item: "pr-2",
	parent: "pr-2",
};

const TARGETS = "items-center *:pointer-events-auto";

const GAPS: Record<RowVariant, string> = {
	inset: "ml-1",
	flush: "ml-2",
	header: "",
	band: "gap-1",
	entry: "ml-2",
	title: "",
	divider: "gap-1",
	fill: "",
	item: "ml-2",
	parent: "ml-2",
};

const REVEALS: Record<RowReveal, string> = {
	hover: "hidden group-hover:flex group-focus-within:flex",
	pointer: "hidden group-hover:flex",
	fade: "flex opacity-0 transition-opacity motion-reduce:transition-none group-hover:opacity-100 group-focus-within:opacity-100",
	always: "flex",
};

const REVEALS_IN_PLACE: Record<RowReveal, string> = {
	hover: "flex invisible group-hover:visible group-focus-within:visible",
	pointer: "flex invisible group-hover:visible",
	fade: REVEALS.fade,
	always: REVEALS.always,
};

const revealed = $derived(
	keepsActionRoom ? REVEALS_IN_PLACE[reveal] : REVEALS[reveal],
);
</script>

{#snippet label()}
	<span
		class={[
			CONTENT,
			detail ? STACKED_LEAD : LEADS[variant],
			LABEL_SPANS[actionsLine],
		]}
		style:padding-left={indent}
		>{@render children?.()}</span
	>
	{#if detail}
		<span class={[DETAIL, DETAIL_SPANS[actionsLine]]}>{@render detail()}</span>
	{/if}
{/snippet}

<!--
	The action column lets the pointer through everywhere but on an action, so a click in a
	gap still lands on the row. Only the snippet's top-level elements take the pointer back,
	so a wrapper around two actions would swallow the click between them.

	Each role has its own branch, since the linter reads a role only where it is written out
	and rejects `aria-selected` on a button without one.
-->
<div
	class={[
		CONTAINER,
		wrapActions && "row-wrap-actions",
		SHAPES[variant],
		variant === "divider" && (first ? "shadow-hairline" : "row-ruled"),
		TONES[tone],
		busy && "animate-dim-late",
		tone !== "current" && WEIGHTS[variant],
		hover && tone !== "current" && !selected && HOVERS[variant],
		selected && SELECTED,
	]}
>
	{#if role === "option"}
		<button
			{type}
			role="option"
			tabindex={stop}
			aria-selected={selected}
			class={[PRIMARY, detail && STACKED, POINTERS[variant]]}
			data-tooltip={tooltip}
			aria-busy={busy || undefined}
			{...rest}
		>
			{@render label()}
		</button>
	{:else if role === "treeitem"}
		<button
			{type}
			role="treeitem"
			tabindex={stop}
			aria-selected={selected}
			class={[PRIMARY, detail && STACKED, POINTERS[variant]]}
			data-tooltip={tooltip}
			aria-busy={busy || undefined}
			{...rest}
		>
			{@render label()}
		</button>
	{:else}
		<button
			{type}
			tabindex={stop}
			class={[PRIMARY, detail && STACKED, POINTERS[variant]]}
			data-tooltip={tooltip}
			aria-busy={busy || undefined}
			{...rest}
		>
			{@render label()}
		</button>
	{/if}
	<div
		class={[
			ACTIONS,
			ACTION_LINES[actionsLine],
			actionsLine === "label" && (detail ? STACKED_TRAIL : TRAILS[variant]),
		]}
	>
		{#if actions}
			<div class={[TARGETS, GAPS[variant], revealed]}>{@render actions()}</div>
		{/if}
	</div>
</div>

<style>
.row {
	display: grid;
	grid-template-columns: minmax(0, 1fr) auto;
}
.row-wrap-actions {
	position: relative;
	display: flex;
	flex-wrap: wrap;
	align-items: center;
	height: auto;
}
.row-wrap-actions > button {
	display: flex;
	flex: 1 1 max-content;
	max-width: 100%;
	min-width: 0;
	min-height: var(--bar-h);
}
.row-wrap-actions > button::after {
	content: "";
	position: absolute;
	inset: 0;
}
.row-wrap-actions > div {
	position: relative;
	margin-inline-start: auto;
}
.row-wrap-actions > div:has(:global(button)) {
	min-height: var(--bar-h);
}
.row-ruled {
	box-shadow: var(--shadow-hairline-top), var(--shadow-hairline);
}
.row-current {
	box-shadow: inset 0 0 0 1px var(--color-border-strong);
}
</style>
