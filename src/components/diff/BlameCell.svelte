<script lang="ts">
import CircleSlash from "@lucide/svelte/icons/circle-slash";
import EyeOff from "@lucide/svelte/icons/eye-off";
import { fromAction } from "svelte/attachments";
import { DIFF_ROW_FONT } from "../../lib/diff/row-metrics.js";
import type {
	BlameColumn,
	BlameCell as Cell,
} from "../../lib/history/blame-column.svelte.js";
import { showBlameRunMenu } from "../../lib/history/blame-run-menu.js";
import {
	creditDetail,
	type LineAuthor,
	refusalDetail,
	refusalLabel,
	uncommittedLabel,
} from "../../lib/history/line-author.js";
import { currentMinute } from "../../lib/now.svelte.js";
import { compactLabel } from "../../lib/relative-time.js";
import { promptTooltip } from "../../lib/tooltip.js";
import HitArea from "../../lib/ui/HitArea.svelte";
import Avatar from "../Avatar.svelte";

interface Props {
	column: BlameColumn;
	cell: Cell;
	/** How much of a run's author the cell has room for: the disc, the name and
	 *  the age, the disc and the age, or the disc alone. */
	names: "full" | "dated" | "disc";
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

let { column, cell, names, atTop, width, onopen, onbefore }: Props = $props();

function showMenu(event: MouseEvent, change: LineAuthor) {
	event.preventDefault();
	void showBlameRunMenu({ change, onopen, onbefore });
}

const author = $derived(
	(cell.kind === "start" || cell.kind === "continued") &&
		cell.change.commit !== null
		? cell.change.name
		: null,
);
const color = $derived(author === null ? undefined : column.colorOf(author));
const pointed = $derived(author !== null && column.pointed === author);
const passedBy = $derived(
	author !== null && column.pointed !== null && !pointed,
);
const named = $derived(
	cell.kind === "start" || (cell.kind === "refused" && cell.starts) || atTop,
);
</script>

{#snippet run(change: LineAuthor)}
	{@const passedOver = change.credit === "passed_over_ignored"}
	{#if named || passedOver}
		<span class="blame-label" class:alone={names === "disc"}>
			{#if named}
				<Avatar name={change.name} size={16} tone="author" />
				{#if names === "full"}
					<span class="blame-name">{change.name}</span>
				{/if}
				{#if names === "full" || (names === "dated" && !passedOver)}
					<span class="blame-age"
						>{compactLabel(change.time, currentMinute())}</span
					>
				{/if}
			{/if}
			{#if passedOver && names !== "disc"}
				<span class="blame-mark"><EyeOff size={12} aria-hidden="true" /></span>
			{/if}
		</span>
	{/if}
{/snippet}

<!-- What the cell says where no commit holds the run: `text`, after `mark` or
     as `mark` alone where the cell has no room for words. -->
{#snippet note(text: string, detail: string, mark: "ring" | "slash")}
	<span
		class="blame-label"
		class:alone={names === "disc"}
		{@attach fromAction(promptTooltip, () => detail)}
	>
		{#if mark === "ring"}
			<span class="blame-ring"></span>
		{:else if names !== "full"}
			<span class="blame-slash"
				><CircleSlash size={12} aria-hidden="true" /></span
			>
		{/if}
		<span class={names === "full" ? "blame-note" : "sr-only"}>{text}</span>
	</span>
{/snippet}

<!-- Out of the Tab order, since a keyboard reader reaches the same change
     through the credit of the line the arrow keys move to. -->
<span
	class="blame-cell"
	class:run-start={cell.kind === "start" ||
		(cell.kind === "refused" && cell.starts)}
	class:pointed
	class:passed-by={passedBy}
	class:ruled={names !== "disc"}
	style:--author={color === undefined ? undefined : `var(--author-${color})`}
	style:width
	style:line-height={DIFF_ROW_FONT.lineHeight}
>
	{#if cell.kind === "refused"}
		{#if named}
			{@render note(
				refusalLabel(cell.reason),
				refusalDetail(cell.reason),
				"slash",
			)}
		{/if}
	{:else if cell.kind !== "none"}
		{@const change = cell.change}
		{#if change.commit === null}
			{#if named}
				{@const label = uncommittedLabel(change)}
				{@render note(label, label, "ring")}
			{/if}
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
				onpointerenter={() => column.point(change.name)}
				onpointerleave={() => column.point(null)}
				{@attach fromAction(promptTooltip, () => detail)}
			>
				{@render run(change)}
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
	user-select: none;
	transition: background-color var(--duration-fast) var(--ease-standard);
}
.ruled {
	border-right: 1px solid var(--color-border);
}
.run-start {
	box-shadow: inset 0 1px 0 var(--color-border);
}
/* One line of the row's height, at the top of the cell however tall the row
   wraps. */
.blame-label {
	display: flex;
	align-self: flex-start;
	align-items: center;
	gap: var(--space-2);
	width: 100%;
	height: 1lh;
	min-width: 0;
	padding-inline: var(--space-2);
	font-family: var(--font-sans);
	font-size: var(--text-small);
	white-space: nowrap;
	transition: opacity var(--duration-fast) var(--ease-standard);
}
.alone {
	justify-content: center;
}
.blame-name,
.blame-note {
	overflow: hidden;
	text-overflow: ellipsis;
	min-width: 0;
	margin-right: auto;
	color: var(--color-text);
}
.blame-note {
	color: var(--color-text-muted);
}
.blame-age {
	flex: none;
	margin-left: auto;
	color: var(--color-text-muted);
}
.blame-mark {
	display: flex;
	flex: none;
	margin-left: auto;
	color: var(--color-text-muted);
}
.blame-age + .blame-mark {
	margin-left: 0;
}
/* The size of an author's disc, hollow, since nobody holds the line yet. */
.blame-ring {
	flex: none;
	width: calc(4 * var(--u));
	height: calc(4 * var(--u));
	border: 1px dashed var(--color-text-muted);
	border-radius: var(--radius-pill);
}
.blame-slash {
	display: flex;
	flex: none;
	justify-content: center;
	width: calc(4 * var(--u));
	color: var(--color-text-muted);
}

/* Every run of the author under the pointer lights in their color, over its
   whole extent, and the other authors' step back. */
.pointed {
	background: color-mix(in oklch, var(--author) 30%, transparent);
}
.pointed .blame-age,
.pointed .blame-mark {
	color: var(--color-text);
}
.passed-by .blame-label {
	opacity: 0.4;
}

@media (prefers-reduced-motion: reduce) {
	.blame-cell,
	.blame-label {
		transition: none;
	}
}
</style>
