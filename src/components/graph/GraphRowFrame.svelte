<script lang="ts">
import type { Snippet } from "svelte";
import type { DiffStat } from "../../lib/command-replies.js";
import type { ColumnVisibility } from "../../lib/graph/column-visibility.js";
import { MESSAGE_FLOOR } from "../../lib/graph/column-widths.js";
import { clickOf, type RowClick } from "../../lib/graph/compare-select.js";
import {
	COLUMN_PADDING_X,
	TABLE_INSET_X,
} from "../../lib/graph/graph-constants.js";
import type { SearchStanding } from "../../lib/graph/graph-search.svelte.js";
import DiffSize from "./DiffSize.svelte";

interface Props {
	selected: boolean;
	standing: SearchStanding | null;
	mark?: "in-review" | "range-start" | undefined;
	columnVisibility: ColumnVisibility;
	/** Undefined until it is counted. Zeros are a real empty or binary commit. */
	diffStat: DiffStat | undefined;
	message: Snippet;
	author?: Snippet;
	date?: Snippet;
	sha?: Snippet;
	onselect: (click: RowClick) => void;
	oncontextmenu?: (e: MouseEvent) => void;
	onenter: () => void;
	onleave: () => void;
	onfocus: () => void;
}

const {
	selected,
	standing,
	mark,
	columnVisibility,
	diffStat,
	message,
	author,
	date,
	sha,
	onselect,
	oncontextmenu,
	onenter,
	onleave,
	onfocus,
}: Props = $props();

const isMatch = $derived(standing === "current" || standing === "match");
const unfilled = $derived(!selected && !isMatch);
</script>

<div
	data-testid="commit-row"
	data-search-standing={standing}
	role="option"
	aria-selected={selected}
	tabindex="-1"
	class="group relative flex h-row items-center cursor-pointer text-body text-text"
	class:hover:bg-hover={unfilled}
	class:bg-search-current={standing === "current"}
	class:bg-search-match={standing === "match"}
	class:bg-selected-row={selected && !isMatch}
	class:bg-warning-bg={unfilled && mark === "range-start"}
	class:bg-review-session={unfilled && mark === "in-review"}
	class:ring-1={mark === "range-start"}
	class:ring-inset={mark === "range-start"}
	class:ring-warning={mark === "range-start"}
	class:search-dim={unfilled && standing === "passed-by"}
	style:padding-inline="{TABLE_INSET_X}px"
	onclick={(e) => onselect(clickOf(e))}
	onkeydown={(e) => {
		if (e.key === "Enter" || e.key === " ") {
			e.preventDefault();
			onselect("plain");
		}
	}}
	{oncontextmenu}
	onmouseenter={onenter}
	onmouseleave={onleave}
	{onfocus}
>
	{#if columnVisibility.ref}
		<div
			data-column="ref"
			class="flex-shrink-0"
			style:padding="0 {COLUMN_PADDING_X}px"
		></div>
	{/if}

	{#if columnVisibility.graph}
		<div
			data-column="graph"
			class="relative z-1 flex items-center flex-shrink-0 overflow-hidden"
			style:padding="0 {COLUMN_PADDING_X}px"
		></div>
	{/if}

	<div
		data-column="message"
		class="flex-1 self-stretch flex items-center gap-2 overflow-hidden"
		style:padding="0 {COLUMN_PADDING_X}px"
		style:min-width="{MESSAGE_FLOOR}px"
	>
		{@render message()}
	</div>

	{#if columnVisibility.diff}
		<DiffSize stat={diffStat} />
	{/if}

	{#if columnVisibility.author}
		<div
			data-column="author"
			class="flex-shrink-0 flex items-center text-callout text-text-muted"
			style:padding="0 {COLUMN_PADDING_X}px"
		>
			{@render author?.()}
		</div>
	{/if}

	{#if columnVisibility.date}
		<div
			data-column="date"
			class="flex-shrink-0 overflow-hidden whitespace-nowrap text-small text-text-muted"
			style:padding="0 {COLUMN_PADDING_X}px"
		>
			{@render date?.()}
		</div>
	{/if}

	{#if columnVisibility.sha}
		<div
			data-column="sha"
			class="flex-shrink-0 overflow-hidden whitespace-nowrap text-small"
			style:padding="0 {COLUMN_PADDING_X}px"
		>
			{@render sha?.()}
		</div>
	{/if}
</div>

<style>
.search-dim {
	opacity: var(--opacity-passed-by);
}
</style>
