<script lang="ts" module>
import type { DiffOrigin, Side } from "../../lib/command-replies.js";

/** One number beside a line's code, and the sides of the change it counts on. */
export interface LineNumber {
	readonly column: Side | "Old New";
	readonly value: number | null;
}

const RAIL: Record<DiffOrigin, string> = {
	Add: "diff-line-add",
	Delete: "diff-line-delete",
	Context: "diff-line-context",
	NoNewline: "diff-line-context",
};
</script>

<script lang="ts">
// One line of a diff's source: its marker, its numbers and its code. The
// numbers are the grip a press selects the line from, where it can be selected.
import type { Snippet } from "svelte";
import type { DiffLine } from "../../lib/command-replies.js";
import { type DiffLayout, isCredited } from "../../lib/diff-layout.svelte.js";
import type { LineMarker } from "../../lib/diff-rows.js";
import { gripLabel } from "../../lib/diff-utils.js";
import type { LineGrip } from "../../lib/line-grip.js";
import type { LineMark } from "../../lib/line-mark.js";
import type { HunkPlace } from "../../lib/line-selection.svelte.js";
import type { LineSide } from "../../lib/shown-file.js";
import GutterGrip from "../../lib/ui/GutterGrip.svelte";
import { diffLineText } from "./DiffLineText.svelte";
import RowCredit from "./RowCredit.svelte";
import ThreadMarker from "./ThreadMarker.svelte";

interface Props {
	layout: DiffLayout;
	/** The row the line is on, and which half of it in a split layout. */
	row: number;
	half?: LineSide;
	place: HunkPlace & {
		readonly lineIndex: number;
		readonly flatIndex?: number;
	};
	line: DiffLine;
	marker: LineMarker | null;
	numbers: readonly LineNumber[];
	/** Null where a press on the numbers selects nothing. */
	grip: LineGrip | null;
	mark: LineMark;
	/** The selection's actions, on the line that holds them. */
	actions?: Snippet;
	/** Whether the reader's credit draws at the end of the line. */
	showsCredit?: boolean;
	/** Whether the line is lit as part of the run a jump landed on. */
	lit?: boolean;
}

let {
	layout,
	row,
	half,
	place,
	line,
	marker,
	numbers,
	grip,
	mark,
	actions,
	showsCredit = actions === undefined,
	lit = false,
}: Props = $props();

const credited = $derived(isCredited(layout, row, half ?? "new"));
const match = $derived(
	layout.given.activeMatch?.row === row &&
		(half === undefined || layout.given.activeMatch.side === half)
		? layout.given.activeMatch
		: null,
);
</script>

{#snippet lineNumbers()}
	{#each numbers as { column, value } (column)}
		<span class="gutter-num" data-range-column={column}>{value ?? ""}</span>
	{/each}
{/snippet}

<!-- The break is unconditional, since a row's height is its columns over the
     columns a line holds, which is a height only when every line fills up. -->
{#snippet code()}
	<span
		class={[
			"diff-line-content select-text cursor-text",
			layout.view.wrapActive
				? "whitespace-pre-wrap break-all"
				: "whitespace-pre break-normal",
		]}
		data-code-line={half ?? ""}
		data-row={row}
		>{@render diffLineText(line, layout.given.showInvisibles, match)}</span
	>
{/snippet}

<div
	class={[
		"diff-line flex items-start px-2 text-diff-text",
		RAIL[line.origin],
		half && "split-cell",
		half === "old" && "split-cell-left",
		mark.selected && "in-selection",
		mark.first && "selection-first",
		mark.last && "selection-last",
		actions && "holds-action",
		credited && "credited-line",
		lit && "run-flash",
	]}
	data-side={half}
	data-line-path={place.path}
	data-hunk-index={place.hunkIndex}
	data-line-index={place.lineIndex}
	data-flat-index={place.flatIndex}
>
	<ThreadMarker {marker} origin={line.origin} />
	{#if grip}
		<GutterGrip aria-label={gripLabel(line)} {...grip}
			>{@render lineNumbers()}</GutterGrip
		>
	{:else}
		<span class="inline-flex shrink-0 select-none"
			>{@render lineNumbers()}</span
		>
	{/if}
	{#if half}
		<div class="split-window overflow-clip">
			<div
				class="split-pan min-w-full"
				class:pan-left={half === "old"}
				class:pan-right={half === "new"}
				class:w-full={layout.view.wrapActive}
				class:w-max={!layout.view.wrapActive}
			>
				{@render code()}
			</div>
		</div>
	{:else}
		{@render code()}
	{/if}
	{#if actions}
		{@render actions()}
	{:else if credited && showsCredit && layout.given.credit}
		<RowCredit
			credit={layout.given.credit}
			onopen={layout.given.onopencredit}
			onbefore={layout.given.onopenbefore}
		/>
	{/if}
</div>

<style>
/* Change-indicator accent bar: saturated for add/delete, neutral rail for context.
     Every line carries the 3px border so columns stay aligned regardless of origin. */
.diff-line {
	position: relative;
	/* Own stacking context so the z-index:-1 hover overlay below resolves
       against this line (painting over its background) instead of slipping
       behind it. */
	isolation: isolate;
	font-family: var(--font-mono);
	font-size: var(--diff-code-size);
	line-height: var(--diff-code-leading);
	border-left: 3px solid var(--color-border);
}
.diff-line-add {
	background: var(--color-diff-add-bg);
	border-left-color: var(--color-diff-add);
}
.diff-line-delete {
	background: var(--color-diff-delete-bg);
	border-left-color: var(--color-diff-delete);
}

/* Faint tint across the line while hovering its numbers, since they and not the
     code arm the selection. Painted as a z-index:-1 overlay so it tints over the
     line's own background without hiding it. */
.diff-line:has(:global([data-gutter-grip]:is(:hover, :focus-visible)))::after {
	content: "";
	position: absolute;
	inset: 0;
	z-index: -1;
	background: color-mix(in oklch, var(--color-hover) 60%, transparent);
	pointer-events: none;
}

/* Exactly the width the row model counts for a number column, its characters
   plus the gap after them, so every line's code starts at one x whatever its
   number's digit count. */
.gutter-num {
	flex: none;
	width: var(--diff-number-width);
	box-sizing: content-box;
	text-align: right;
	color: var(--color-text-muted);
	padding-right: var(--space-2);
}
:global([data-gutter-grip]:is(:hover, :focus-visible)) .gutter-num {
	color: var(--color-text-strong);
}

/* The code fills the rest of the row, every pixel of it, so a press anywhere
   beside a line's text lands on that line. */
.diff-line-content {
	flex: 1 1 0;
	align-self: stretch;
	min-width: 0;
}

/* One half of a split row. `clip` rather than `hidden` so a cell never becomes a
     scroll container and cannot steal a wheel or be scrolled by focus. */
.split-cell {
	flex: none;
	width: var(--split-half);
	overflow: clip;
}
/* The divider between the halves. Under border-box it comes out of the left
     half's own width, so the right half's ceiling over-reserves by this 1px,
     which lets the pan reach a pixel past the last character and never stop
     short of it. */
.split-cell-left {
	border-right: 1px solid var(--color-border);
}

/* The window the pan happens inside. The numbers are its sibling, not its child,
     so they stay put while the code moves. */
.split-window {
	flex: 1;
	min-width: 0;
}
/* The pan, clamped to this side's own end so a short side stops where its text
     does instead of panning into blank. It rides the content INSIDE the clipping
     window, never the window: transforming the clipper moves its clip box too,
     which slides the whole half out of the cell instead of panning within it.
     The pan's width is `max-content` only while unwrapped: that is what gives a
     line its full width to translate across, and a wrapped half has nothing to
     pan, so max-content there would run the line past the window instead of
     wrapping into the height `rowHeights` predicted for it. */
.pan-left {
	transform: translateX(
		calc(
			-1 *
			min(var(--pan-x, 0px), max(0px, var(--max-l) - var(--split-half)))
		)
	);
}
.pan-right {
	transform: translateX(
		calc(
			-1 *
			min(var(--pan-x, 0px), max(0px, var(--max-r) - var(--split-half)))
		)
	);
}
</style>
