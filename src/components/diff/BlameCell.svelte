<script lang="ts">
import EyeOff from "@lucide/svelte/icons/eye-off";
import { fromAction } from "svelte/attachments";
import type {
	BlameColumn,
	BlameCell as Cell,
} from "../../lib/blame-column.svelte.js";
import { showBlameRunMenu } from "../../lib/blame-run-menu.js";
import {
	type BlameCredit,
	creditDetail,
	type LineAuthor,
	refusalDetail,
	refusalLabel,
	uncommittedLabel,
} from "../../lib/line-author.js";
import { currentMinute } from "../../lib/now.svelte.js";
import { compactLabel } from "../../lib/relative-time.js";
import { DIFF_ROW_FONT } from "../../lib/row-metrics.js";
import { tooltip } from "../../lib/tooltip.js";
import HitArea from "../../lib/ui/HitArea.svelte";

interface Props {
	column: BlameColumn;
	cell: Cell;
	/** Whether the row is the first the reader sees whole, which names its
	 *  run's author even where the run started above it. */
	atTop: boolean;
	width: string;
	/** Shows the change that last touched the run's lines. */
	onopen: (author: LineAuthor) => void;
	/** Shows the file as it stood just before that change. Without it the
	 *  run's menu offers no way there. */
	onbefore?: (author: LineAuthor) => void;
}

let { column, cell, atTop, width, onopen, onbefore }: Props = $props();

function showMenu(event: MouseEvent, change: LineAuthor) {
	event.preventDefault();
	void showBlameRunMenu({ change, onopen, onbefore });
}

const marked = $derived(
	(cell.kind === "start" || cell.kind === "continued") &&
		cell.change.commit !== null &&
		column.pointed === cell.change.commit,
);
const named = $derived(
	cell.kind === "start" || (cell.kind === "refused" && cell.starts) || atTop,
);
</script>

{#snippet label(name: string, age: string, credit: BlameCredit)}
	{@const passedOver = credit === "passed_over_ignored"}
	{#if named || passedOver}
		<span class="blame-label">
			{#if named}
				<span class="blame-name">{name}</span>
				{#if age !== ""}
					<span class="blame-age">{age}</span>
				{/if}
			{/if}
			{#if passedOver}
				<span class="blame-mark"><EyeOff size={12} aria-hidden="true" /></span>
			{/if}
		</span>
	{/if}
{/snippet}

<!-- Out of the Tab order, since a keyboard reader reaches the same change
     through the credit of the line the arrow keys move to. -->
<span
	class="blame-cell"
	class:run-start={cell.kind === "start" ||
		(cell.kind === "refused" && cell.starts)}
	class:marked
	style:width
	style:line-height={DIFF_ROW_FONT.lineHeight}
>
	{#if cell.kind === "refused"}
		{#if named}
			<span
				class="blame-label"
				{@attach fromAction(tooltip, () => refusalDetail(cell.reason))}
			>
				<span class="blame-refused">{refusalLabel(cell.reason)}</span>
			</span>
		{/if}
	{:else if cell.kind !== "none"}
		{@const change = cell.change}
		{#if change.commit === null}
			{@render label(uncommittedLabel(change), "", "changed")}
		{:else}
			{@const detail = creditDetail(change)}
			<HitArea
				cursor="pointer"
				aria-label="Show where these lines last changed. {detail.replaceAll(
					"\n",
					". ",
				)}"
				onclick={() => onopen(change)}
				oncontextmenu={(event) => showMenu(event, change)}
				onpointerenter={() => column.point(change.commit)}
				onpointerleave={() => column.point(null)}
				{@attach fromAction(tooltip, () => detail)}
			>
				{@render label(
					change.name,
					compactLabel(change.time, currentMinute()),
					change.credit,
				)}
			</HitArea>
		{/if}
	{/if}
</span>

<style>
/* Its width is counted in the row's columns, and it fills the row's height, so
   a wrapped line's run reaches its last row. */
.blame-cell {
	display: flex;
	flex: none;
	align-self: stretch;
	border-right: 1px solid var(--color-border);
	user-select: none;
}
.run-start {
	box-shadow: inset 0 1px 0 var(--color-border);
}
.marked {
	background: var(--color-hover);
}

/* One line of the row's height, at the top of the cell however tall the row
   wraps. */
.blame-label {
	display: flex;
	align-self: flex-start;
	align-items: baseline;
	gap: var(--space-2);
	width: 100%;
	min-width: 0;
	padding-inline: var(--space-2);
	font-family: var(--font-sans);
	font-size: var(--text-small);
	white-space: nowrap;
}
.blame-name {
	overflow: hidden;
	text-overflow: ellipsis;
	min-width: 0;
	margin-right: auto;
	color: var(--color-text);
}
.blame-age {
	flex: none;
	color: var(--color-text-muted);
}
.blame-refused {
	overflow: hidden;
	text-overflow: ellipsis;
	min-width: 0;
	color: var(--color-text-muted);
}
.blame-mark {
	display: flex;
	flex: none;
	align-self: center;
	margin-left: auto;
	color: var(--color-text-muted);
}
.blame-age + .blame-mark {
	margin-left: 0;
}
</style>
