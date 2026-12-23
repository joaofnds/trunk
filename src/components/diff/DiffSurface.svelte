<script lang="ts">
// What every layout of a diff's source draws alike: the list of rows, the
// comments and the composer between them, and the clicks, hovers and keys that
// move the reader's credit from line to line.
import type { Snippet } from "svelte";
import { codeClicks } from "../../lib/diff/code-click.js";
import { type CodeText, codeText } from "../../lib/diff/code-copy.js";
import { codeHovers } from "../../lib/diff/code-hover.js";
import {
	codeKeys,
	inlineCreditKeys,
	splitCreditKeys,
} from "../../lib/diff/code-keys.js";
import type { DiffLayout } from "../../lib/diff/diff-layout.svelte.js";
import { codeLine } from "../../lib/diff/diff-line.js";
import { FIXED_ROW_HEIGHT_VARS } from "../../lib/diff/diff-row-heights.js";
import type { DiffRow } from "../../lib/diff/diff-rows.js";
import { DIFF_ROW_FONT } from "../../lib/diff/row-metrics.js";
import { FLASH_DURATION } from "../../lib/row-flash.svelte.js";
import DiffThreadRow from "./DiffThreadRow.svelte";
import ExactVirtualList from "./ExactVirtualList.svelte";
import RowCredit from "./RowCredit.svelte";
import { SELECTION_ACTIONS_CLEARANCE } from "./SelectionActions.svelte";

interface Props {
	layout: DiffLayout;
	/** A line of code, a pair of them or a header, as the layout draws it. */
	row: Snippet<[DiffRow, number]>;
}

let { layout, row }: Props = $props();

const { given, view } = $derived(layout);
const credit = $derived(given.credit?.enabled ? given.credit : null);
const blameInset = $derived(layout.split ? undefined : view.blameW);

/** Where the credit ends, against the edge of the half its line is on. */
const creditEnd = $derived(
	layout.split && given.credit?.chosenLine?.side === "old"
		? "calc(100cqi - var(--split-half) + var(--space-2))"
		: "var(--space-2)",
);

const codeOf: CodeText = (index, half) => {
	const at = lineAt(index, half);
	return at && codeLine(at.line);
};

/** The line under a code cell, which names its half and names none in a layout
 *  with one column. */
function lineAt(index: number, half: string) {
	return layout.lineAt(index, half === "old" ? "old" : "new");
}

function creditRow(index: number, half: string) {
	const at = lineAt(index, half);
	if (at) void given.credit?.choose(at.file, at.line, at.side);
}

function pointAtRow(index: number, half: string) {
	const at = lineAt(index, half);
	if (at) void given.credit?.point(at.file, at.line, at.side);
}
</script>

{#snippet listRow(
	item: DiffRow,
	index: number,
	activeRangeThreadId: string | null,
)}
	{#if item.kind === "comment"}
		<div
			class="pan-pinned"
			class:comment-row={item.attachedRanges === undefined}
			class:split={layout.split}
		>
			<DiffThreadRow
				{item}
				{activeRangeThreadId}
				repoPath={given.repoPath}
				folds={given.folds}
				editorSessionForThread={given.editorSessionForThread}
				split={layout.split}
			/>
		</div>
	{:else if item.kind === "composer"}
		<div class="composer-row pan-pinned"
			>{@render given.composer?.card("row")}</div
		>
	{:else if item.kind === "binary"}
		<div class="binary-row pan-pinned">{item.text}</div>
	{:else}
		{@render row(item, index)}
	{/if}
{/snippet}

{#snippet over(rowTops: ArrayLike<number>)}
	{#if given.credit}
		<RowCredit
			credit={given.credit}
			row={layout.creditedRow.element}
			{rowTops}
			end={creditEnd}
			onopen={given.onopencredit}
			onbefore={given.onopenbefore}
		/>
	{/if}
{/snippet}

<div
	class="list-area"
	style:--diff-flash-duration={FLASH_DURATION}
	style:--blame-inset-old={blameInset}
	style:--blame-inset-new={blameInset}
	style:--diff-file-header-height={FIXED_ROW_HEIGHT_VARS[
		"--diff-file-header-height"
	]}
	style:--diff-hunk-header-height={FIXED_ROW_HEIGHT_VARS[
		"--diff-hunk-header-height"
	]}
	style:--diff-binary-row-height={FIXED_ROW_HEIGHT_VARS[
		"--diff-binary-row-height"
	]}
	style:--diff-composer-row-height={FIXED_ROW_HEIGHT_VARS[
		"--diff-composer-row-height"
	]}
	style:--diff-code-size={DIFF_ROW_FONT.fontSize}
	style:--diff-code-leading={DIFF_ROW_FONT.lineHeight}
	style:--diff-number-width={view.gutterW}
	style:--diff-marker-width={view.markerW}
	style:--code-tab-stop={view.codeTabStop}
	data-code-selection
	{@attach codeText(codeOf)}
	{@attach codeClicks(creditRow)}
	{@attach credit && codeHovers(pointAtRow, () => credit.chosenLine !== null)}
	{@attach credit &&
		codeKeys(
			(layout.split ? splitCreditKeys : inlineCreditKeys)({
				credit,
				rowCount: () => layout.model.rows.length,
				lineAt: (index, half) => layout.lineAt(index, half),
				topRow: () => layout.list?.topIndex() ?? 0,
				reveal: (index) => layout.list?.revealIndex(index),
				onopen: given.onopencredit,
			}),
		)}
	bind:this={view.pane.element}
>
	{#if view.ready}
		<ExactVirtualList
			bind:this={layout.list}
			items={layout.model.rows}
			rangeEdgeAt={(index, threadId) => view.rangeEdgeAt(index, threadId)}
			heights={view.heights}
			contentWidth={view.contentWidth}
			trailingSpace={SELECTION_ACTIONS_CLEARANCE}
			renderItem={listRow}
			{over}
		/>
	{/if}

	<div
		class="metrics-probe"
		bind:this={view.pane.probe}
		style:font-family={DIFF_ROW_FONT.fontFamily}
		style:font-size={DIFF_ROW_FONT.fontSize}
		style:line-height={DIFF_ROW_FONT.lineHeight}
	></div>
</div>

<style>
.list-area {
	position: absolute;
	inset: 0;
}

/* Pinned against the pan: one viewport wide and held at the scrollport's left
   edge, so a wide file scrolling sideways leaves it where it is. */
.pan-pinned {
	position: sticky;
	left: 0;
	width: 100cqi;
}

.metrics-probe {
	position: absolute;
	top: 0;
	left: 0;
	visibility: hidden;
	pointer-events: none;
	z-index: -1;
}

.comment-row {
	padding: var(--space-2) var(--space-2) var(--space-2) var(--space-3);
	box-sizing: border-box;
}
.comment-row.split {
	padding-inline-start: var(--space-2);
}

/* The composer row holds its declared height, and the card fills it, so the
   height the row model counts is the height drawn. */
.composer-row {
	display: flex;
	height: var(--diff-composer-row-height);
	padding: var(--space-2) var(--space-2) var(--space-2) var(--space-3);
	box-sizing: border-box;
}

.binary-row {
	height: var(--diff-binary-row-height);
	box-sizing: border-box;
	padding: var(--space-2);
	color: var(--color-text-muted);
	font-size: var(--text-callout);
	line-height: var(--text-callout--line-height);
}
</style>
