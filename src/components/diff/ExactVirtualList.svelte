<script lang="ts" generics="TItem">
import type { Snippet } from "svelte";
import { ActiveRange } from "../../lib/diff/active-range.svelte.js";
import {
	DiffListHeights,
	type RowHeight,
} from "../../lib/diff/diff-list-heights.svelte.js";
import { DiffListJumps } from "../../lib/diff/diff-list-jumps.svelte.js";
import { DiffListPlace } from "../../lib/diff/diff-list-place.svelte.js";
import { DiffListViewport } from "../../lib/diff/diff-list-viewport.svelte.js";
import type { RangeEdge } from "../../lib/diff/diff-rows.js";
import { HeldRows } from "../../lib/diff/held-rows.svelte.js";
import { itemAt } from "../../lib/item-at.js";
import type { ThreadReadingPosition } from "../../lib/review/diff-thread-position.js";
import {
	mountedRuns,
	type RowRun,
	rowsAndGaps,
} from "../../lib/virtual-window.js";

interface Props {
	items: readonly TItem[];
	rangeEdgeAt: (
		index: number,
		activeThreadId: string | null,
	) => RangeEdge | undefined;
	heights: readonly RowHeight[];
	contentWidth: string;
	trailingSpace: number;
	renderItem: Snippet<[TItem, number, string | null]>;
	over: Snippet<[ArrayLike<number>]>;
}

let {
	items,
	rangeEdgeAt,
	heights: rowHeights,
	contentWidth,
	trailingSpace,
	renderItem,
	over,
}: Props = $props();

const heights: DiffListHeights = new DiffListHeights({
	heights: () => rowHeights,
	keepPlace: (publish) => place.keep(publish),
});
const viewport: DiffListViewport = new DiffListViewport(heights, {
	rowCount: () => items.length,
	trailingSpace: () => trailingSpace,
	onresize: () => place.followResize(),
});
const place = new DiffListPlace(heights, viewport);
const jumps = new DiffListJumps(heights, viewport, () => items);
const held = new HeldRows(() => viewport.rows);
const range = new ActiveRange(() => viewport.element);

const sections = $derived(heights.sections);
const runs = $derived(
	mountedRuns(viewport.shown, held.indexes, 0, items.length),
);

function onscroll() {
	viewport.follow();
	place.releaseHiddenFocus();
}

function onfocusin(event: FocusEvent) {
	range.focusIn(event.target);
	void place.followFocus(event.target);
}

export function isReady(): boolean {
	return heights.ready;
}

export function focus(): void {
	viewport.element?.focus({ preventScroll: true });
}

export function topIndex(): number {
	return viewport.topIndex();
}

export function firstWholeIndex(): number {
	return viewport.firstWholeIndex();
}

export function verticalScrollRevision(): number {
	return viewport.revision;
}

export function readingThread(): ThreadReadingPosition | null {
	return place.thread;
}

export function restoreThread(position: ThreadReadingPosition): boolean {
	return place.restoreThread(position);
}

export function preservePosition(update: () => void): void {
	place.keepThrough(update);
}

export function scrollToIndex(index: number, onsettled?: () => void): void {
	jumps.toTop(index, onsettled);
}

export function revealIndex(index: number): void {
	jumps.reveal(index);
}

export function revealSearchRow(
	index: number,
	onrevealed: (mark: HTMLElement) => void,
): void {
	jumps.revealMatch(index, onrevealed);
}
</script>

{#snippet mountedRow(index: number)}
	{@const edge = rangeEdgeAt(index, range.threadId)}
	<div
		data-range-row={edge === undefined ? undefined : ""}
		class="diff-item contents"
		class:range-edge-row={edge !== undefined}
	>
		{@render renderItem(itemAt(items, index), index, range.threadId)}
		{#if edge}
			<div
				class="range-edge-pin"
				data-range-side={edge.side}
				data-active-range={edge.threadId === range.threadId ? "" : undefined}
			>
				<span
					class="range-edge"
					class:range-edge-start={edge.start}
					data-range-edge={edge.threadId}
					aria-hidden="true"
				></span>
			</div>
		{/if}
	</div>
{/snippet}

{#snippet mountedRows(runs: readonly RowRun[], top: number)}
	{#each rowsAndGaps(runs, top, heights.offsets) as entry (entry.key)}
		{#if entry.kind === "gap"}
			<div style:height="{entry.height}px"></div>
		{:else}
			{@render mountedRow(entry.row)}
		{/if}
	{/each}
{/snippet}

<section
	data-testid="diff-viewport"
	data-thread-scroll
	aria-label="Diff content"
	class="exact-virtual-viewport h-full overflow-x-auto overflow-y-auto overscroll-x-none"
	tabindex="-1"
	bind:this={viewport.element}
	{onscroll}
	{onfocusin}
	onfocusout={range.onfocusout}
	onpointerover={range.onpointerover}
	onpointerout={range.onpointerout}
	onpointermove={range.onpointermove}
>
	<div
		data-testid="diff-content"
		class="relative min-w-full"
		style:height="{viewport.contentHeight}px"
		style:width={contentWidth}
	>
		<div
			data-testid="diff-surface"
			class="sticky top-0 w-full min-w-full overflow-clip"
			style:height="{Math.min(viewport.height, viewport.contentHeight)}px"
		>
			<div
				data-testid="diff-rows"
				class="absolute left-0 w-full min-w-full"
				bind:this={viewport.rows}
				style:--pan-x="{viewport.panLeft}px"
				style:top="{(sections.length === 0
					? itemAt(heights.offsets, runs[0]?.start ?? 0)
					: 0) - viewport.renderedTop}px"
			>
				{#if sections.length === 0}
					{@render mountedRows(runs, runs[0]?.start ?? 0)}
				{:else}
					{#each sections as section (section.key)}
						{#if section.kind === "measured"}
							<div
								class="flow-root"
								data-measured-row={section.key}
								inert={!heights.ready ||
									section.index < viewport.shown.start ||
									section.index >= viewport.shown.end}
								{@attach heights.measure}
							>
								{@render mountedRow(section.index)}
							</div>
						{:else}
							<div
								class="flow-root"
								style:height="{itemAt(heights.offsets, section.end) -
									itemAt(heights.offsets, section.start)}px"
							>
								{#if heights.ready}
									{@render mountedRows(
										mountedRuns(
											viewport.shown,
											held.indexes,
											section.start,
											section.end,
										),
										section.start,
									)}
								{/if}
							</div>
						{/if}
					{/each}
				{/if}
			</div>
			<div
				class="absolute inset-x-0 flex h-0"
				style:top="{-viewport.renderedTop}px"
			>
				{@render over(heights.offsets)}
			</div>
		</div>
	</div>
</section>

<style>
/* Overlay the marker in the existing gutter without changing a row's height,
   text layout, or horizontal pan. The card begins at the same gutter inset. */
.diff-item.range-edge-row {
	display: grid;
	grid-template-columns: minmax(0, 1fr);
}
.range-edge-row > :global(*) {
	grid-area: 1 / 1;
	min-width: 0;
}
.range-edge-pin {
	position: sticky;
	inset-inline-start: 0;
	width: 100cqi;
	display: grid;
	grid-template-columns: auto 1fr;
	align-items: stretch;
	padding-inline: var(--space-2);
	pointer-events: none;
	z-index: 1;
}
/* Past the blame column, where one shows, so the edge keeps beside the line
   numbers. The side's own rule in the split layout outranks these. */
.range-edge-pin:where([data-range-side="Old"]) {
	padding-inline-start: calc(var(--space-2) + var(--blame-inset-old));
}
.range-edge-pin:where([data-range-side="New"]) {
	padding-inline-start: calc(var(--space-2) + var(--blame-inset-new));
}
.range-edge {
	box-sizing: content-box;
	width: 0;
	border: 1px solid var(--comment-range-edge);
}
.range-edge-start {
	margin-block-start: var(--space-1);
	border-start-start-radius: var(--radius);
}
.range-edge-pin[data-active-range] .range-edge,
.range-edge-row:has(:global(:is(.diff-line, .split-row)[data-lit]))
	.range-edge {
	border-color: var(--comment-range-active);
}
.exact-virtual-viewport {
	--comment-range-edge: color-mix(
		in oklch,
		var(--color-info) 70%,
		var(--color-bg)
	);
	--comment-range-active: var(--color-info);
	--range-number-color: var(--comment-range-active);
	/* Native scroll anchoring would fight the virtual list's height arithmetic. */
	overflow-anchor: none;
}
/* The edge goes on down beside a range's card (DiffThreadRow.svelte). */
.exact-virtual-viewport :global(.range-card [data-rail]) {
	box-sizing: content-box;
	width: 0;
	border: 1px solid var(--comment-range-edge);
	border-end-start-radius: var(--radius);
}
.exact-virtual-viewport :global(.range-card[data-range-active] [data-rail]) {
	border-color: var(--comment-range-active);
}
.exact-virtual-viewport
	:global(.range-card[data-range-active] [data-range-label]),
.range-edge-row:has(> .range-edge-pin[data-active-range][data-range-side="Old"])
	:global([data-range-column~="Old"]),
.range-edge-row:has(> .range-edge-pin[data-active-range][data-range-side="New"])
	:global([data-range-column~="New"]) {
	color: var(--range-number-color);
	font-weight: var(--weight-semibold);
}
.range-edge-row:has(:global(:is(.diff-line, .split-row)[data-lit])) {
	--range-number-color: var(--color-diff-text);
}
</style>
