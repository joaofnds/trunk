<script lang="ts">
import { untrack } from "svelte";
import type { Side } from "../../lib/command-replies.js";
import { SplitDiff } from "../../lib/diff/diff-layout.svelte.js";
import { splitSide } from "../../lib/diff/diff-line.js";
import type { DiffNav } from "../../lib/diff/diff-nav.js";
import type { DiffRow } from "../../lib/diff/diff-rows.js";
import {
	type HunkLayoutProps,
	hunkLayoutRows,
	hunkLinePlace,
} from "../../lib/diff/hunk-layout.js";
import { hunkLineGrip } from "../../lib/diff/line-grip.js";
import { lineMark } from "../../lib/diff/line-mark.js";
import type { LineSide } from "../../lib/files/shown-file.js";
import type { ContentMode } from "../../lib/types.js";
import BlameCell from "./BlameCell.svelte";
import CodeLine from "./CodeLine.svelte";
import DiffHeaderRow from "./DiffHeaderRow.svelte";
import DiffSurface from "./DiffSurface.svelte";
import SelectionActions from "./SelectionActions.svelte";

interface Props extends HunkLayoutProps {
	contentMode: ContentMode;
}

type PairRow = Extract<DiffRow, { readonly kind: "pair" }>;

const props: Props = $props();

const layout = new SplitDiff(
	untrack(() => props),
	() => hunkLayoutRows(props, props.contentMode),
);

export const nav: DiffNav = layout.view;

/** The side of a pair row the selection's actions sit on, the side its last
 *  line belongs to, or null when the row does not hold it. */
function actionSide({ path, hunkIndex, row }: PairRow): Side | null {
	const place = props.hunks.selectionActions;
	if (place?.path !== path || place.hunkIndex !== hunkIndex) return null;

	const cell = [row.left, row.right].find(
		(half) => half?.lineIndex === place.lineIndex,
	);
	return cell ? splitSide(cell.line) : null;
}
</script>

{#snippet half(
	item: PairRow,
	index: number,
	side: LineSide,
	holdsActions: boolean,
)}
	{@const cell = side === "old" ? item.row.left : item.row.right}
	{#if cell}
		{@const { line, lineIndex } = cell}
		<CodeLine
			{layout}
			row={index}
			half={side}
			place={{ path: item.path, hunkIndex: item.hunkIndex, lineIndex }}
			{line}
			marker={side === "old" ? item.markerLeft : item.markerRight}
			numbers={side === "old"
				? [{ column: "Old", value: line.old_lineno }]
				: [{ column: "New", value: line.new_lineno }]}
			grip={hunkLineGrip(
				props.hunks.selection,
				hunkLinePlace(props.fileDiffs, item, lineIndex),
			)}
			mark={lineMark(lineIndex, (place) =>
				props.hunks.selection.has(item, place),
			)}
			showsCredit={!holdsActions}
		/>
	{:else}
		<div class="split-cell split-phantom"></div>
	{/if}
{/snippet}

<!-- Who last changed the row's line, once where both halves show the same
     text, and otherwise the old text's author before the new text's. -->
{#snippet blameBetween(index: number)}
	{@const cells = layout.blameAt(index)}
	<div class="blame-between">
		{#if props.authors.blame}
			{#each cells as cell, column (column)}
				<BlameCell
					column={props.authors.blame}
					{cell}
					names={cells.length === 1 ? "dated" : "disc"}
					atTop={index === layout.topRow}
					width="calc({layout.view.blameW} / {cells.length})"
					onopen={props.authors.open}
					onbefore={props.authors.openBefore}
				/>
			{/each}
		{/if}
	</div>
{/snippet}

{#snippet row(item: DiffRow, index: number)}
	{#if item.kind === "pair"}
		<!-- The row, not the cell, is what the pan is held against: it is pinned at
         the viewport's left edge and spans one viewport, and the two halves
         translate inside it. -->
		{@const actionsOn = actionSide(item)}
		<div
			class="split-row"
			class:holds-action={actionsOn !== null}
			class:run-flash={layout.view.flashLit(index)}
		>
			{@render half(item, index, "old", actionsOn === "Old")}
			{#if props.authors.blame?.file}
				{@render blameBetween(index)}
			{/if}
			{@render half(item, index, "new", actionsOn === "New")}
			{#if actionsOn && props.hunks.selectionActions}
				<!-- On the row rather than in its cell, since a cell clips what
				     overflows it and the action straddles the line's bottom edge. -->
				<div class="split-action" class:split-action-old={actionsOn === "Old"}>
					<SelectionActions
						commentCount={props.hunks.selectionActions.commentCount}
						history={props.hunks.selectionActions.history}
						held={props.hunks.selectionActions.held}
						safeEnd={actionsOn === "Old"}
						oncomment={() => props.hunks.commands.comment("lines", item)}
					/>
				</div>
			{/if}
		</div>
	{:else if item.kind === "hunk-header" || item.kind === "file-header"}
		<DiffHeaderRow {item} view={props} lit={layout.view.flashLit(index)} />
	{/if}
{/snippet}

<div
	class="split-view"
	style:--blame-between={layout.view.blameW}
	style:--max-l="{layout.maxLeftPx}px"
	style:--max-r="{layout.maxRightPx}px"
>
	<DiffSurface {layout} {row} />
</div>

<style>
.split-view {
	--split-half: calc((100cqi - var(--blame-between)) / 2);
	position: absolute;
	inset: 0;
}
/* Once each side has room for a readable card, keep it under its own lines.
   A narrower pane shares its full width with both sides' threads. */
@container (min-width: 640px) {
	.split-view :global(.range-card) {
		width: var(--split-half);
	}
	.split-view :global(.range-card[data-range-side="New"]) {
		margin-inline-start: calc(100cqi - var(--split-half));
	}
	.split-view :global(.range-edge-pin[data-range-side="New"]) {
		padding-inline-start: calc(100cqi - var(--split-half) + var(--space-2));
	}
}

.split-row {
	display: flex;
	position: sticky;
	left: 0;
	width: 100cqi;
}
.split-phantom {
	flex: none;
	width: var(--split-half);
	background: var(--color-diff-phantom-bg);
}
.split-phantom:first-child {
	border-right: 1px solid var(--color-border);
}

/* Spans the half the action belongs to, as a flex row whose end the action's
   track sits at. */
.split-action {
	position: absolute;
	right: 0;
	bottom: 0;
	display: flex;
	width: var(--split-half);
	height: 0;
}
.split-action-old {
	right: auto;
	left: 0;
	padding-inline: var(--space-4);
}

.blame-between {
	display: flex;
	flex: none;
}
</style>
