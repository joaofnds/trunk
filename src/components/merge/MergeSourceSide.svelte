<script lang="ts">
import Check from "@lucide/svelte/icons/check";
import CheckCheck from "@lucide/svelte/icons/check-check";
import ChevronDown from "@lucide/svelte/icons/chevron-down";
import CircleX from "@lucide/svelte/icons/circle-x";
import Plus from "@lucide/svelte/icons/plus";
import { codeText } from "../../lib/diff/code-surface.js";
import { HeldRows } from "../../lib/diff/held-rows.svelte.js";
import { lineEndTabStop } from "../../lib/diff/line-end.js";
import { flattened } from "../../lib/display-text.js";
import { itemAt } from "../../lib/item-at.js";
import type { MergeFile } from "../../lib/merge/merge-file.svelte.js";
import { MERGE_LINE_HEIGHT } from "../../lib/merge/merge-line-height.js";
import type { MergePanes } from "../../lib/merge/merge-panes.svelte.js";
import type { MergeResolution } from "../../lib/merge/merge-resolution.svelte.js";
import type { MergeRows } from "../../lib/merge/merge-rows.svelte.js";
import {
	MERGE_SIDE_NAME,
	type MergeSideRow,
	type SideLine,
} from "../../lib/merge/merge-side-rows.js";
import type { MergeSide } from "../../lib/merge/taken-lines.js";
import { plural } from "../../lib/plural.js";
import Button from "../../lib/ui/Button.svelte";
import Chip from "../../lib/ui/Chip.svelte";
import GutterGrip from "../../lib/ui/GutterGrip.svelte";
import Row from "../../lib/ui/Row.svelte";
import { mountedRuns, rowsAndGaps } from "../../lib/virtual-window.js";
import MergeConflictHeader from "./MergeConflictHeader.svelte";
import MergeLineText from "./MergeLineText.svelte";

interface Props {
	side: MergeSide;
	file: MergeFile;
	resolution: MergeResolution;
	rows: MergeRows;
	panes: MergePanes;
	showInvisibles: boolean;
	onshowbase?: ((row: MergeSideRow, opener: HTMLElement) => void) | undefined;
}

const {
	side,
	file,
	resolution,
	rows,
	panes,
	showInvisibles,
	onshowbase,
}: Props = $props();

const name = $derived(MERGE_SIDE_NAME[side]);
const sides = $derived(file.open?.sides);
const revision = $derived(
	side === "ours" ? sides?.current_label : sides?.incoming_label,
);
const spans = $derived(
	side === "ours" ? sides?.ours_spans : sides?.theirs_spans,
);

let text = $state<HTMLElement | null>(null);
const held = new HeldRows(() => text);
const offsets = $derived(rows.model.offsets);
const runs = $derived(
	mountedRuns(panes.visible, held.indexes, 0, rows.model.rows.length),
);
const top = $derived(runs[0]?.start ?? 0);
const bottom = $derived(runs.at(-1)?.end ?? 0);

function pressLine(line: SideLine, event: MouseEvent) {
	// A key press that activates the control carries the modifiers held for
	// something else.
	const pointer = event.detail > 0;
	resolution.toggleLine(line, pointer && event.shiftKey);
}

function keyOf(row: MergeSideRow): string {
	return `${row.regionIdx}:${row.slot}`;
}

function hiddenLabel(count: number): string {
	if (count === 0) return "hidden context on other side";

	return plural(count, "hidden line");
}
</script>

{#snippet header()}
	<div
		class="h-bar bg-surface border-b border-border flex items-center px-2 gap-2 shrink-0"
	>
		<span
			class="flex flex-1 min-w-0 items-center gap-2"
			data-tooltip={revision
				? `${name.short} · ${flattened(revision)}`
				: name.long}
		>
			<span class="shrink-0 text-callout font-semibold text-text"
				>{name.short}</span
			>
			{#if revision}
				<Chip variant="label" tone="lane" truncate
					><span>{flattened(revision)}</span></Chip
				>
			{/if}
		</span>
		<Button
			size="sm"
			variant={side === "ours" ? "accent" : "incoming"}
			disabled={file.saving || resolution.conflicts.length === 0}
			onclick={() => resolution.takeAll(side)}
			aria-label="Take All {name.short}"
			tooltip="Take All {name.short}"
		>
			<span class="take-all-text"
				>Take All<span class="take-side-name">{` ${name.short}`}</span></span
			>
			<span class="take-all-icon hidden"><CheckCheck size={14} /></span>
		</Button>
	</div>
{/snippet}

{#snippet gap(row: MergeSideRow & { type: "gap" })}
	{@const label = hiddenLabel(row.hiddenBySide[side])}
	<div class="gap-row sticky left-0 z-1" style:height="{row.height}px">
		<Row
			variant="divider"
			tone="muted"
			aria-label="Expand {label}"
			onclick={(e) => panes.unfold(row, side, e.currentTarget)}
		>
			<ChevronDown size={14} />
			{label}
		</Row>
	</div>
{/snippet}

{#snippet lineText(line: SideLine, index: number)}
	<MergeLineText
		{line}
		spans={spans?.[line.lineNum]}
		{index}
		wraps={rows.wraps}
		wrapped={rows.wrapped}
		{showInvisibles}
	/>
{/snippet}

{#snippet conflictLine(row: MergeSideRow, line: SideLine, index: number)}
	{@const taken = resolution.taken.has(line)}
	<div
		class="merge-line shrink-0 flex min-w-0"
		data-conflict={row.regionIdx}
		data-taken={taken || undefined}
		style:height="{row.height}px"
	>
		<div class="source-gutter sticky left-0 z-1">
			<GutterGrip
				aria-pressed={taken}
				aria-label={`${line.lineNum} ${line.text}`}
				tooltip={taken
					? "Remove this line from Output"
					: "Take this line into Output"}
				disabled={file.saving}
				onclick={(e: MouseEvent) => pressLine(line, e)}
			>
				<span
					class="line-no shrink-0 text-right pr-2 text-text-muted select-none"
					>{line.lineNum}</span
				>
				<span class="w-5 shrink-0 flex justify-center">
					{#if taken}
						<span class="icon-taken"
							><Check size={14} class="text-success" /></span
						>
						<span class="icon-remove"
							><CircleX size={14} class="text-danger" /></span
						>
					{:else}
						<span class="icon-add"
							><Plus size={14} class="text-text-muted" /></span
						>
					{/if}
				</span>
			</GutterGrip>
		</div>
		{@render lineText(line, index)}
	</div>
{/snippet}

{#snippet contextLine(row: MergeSideRow, line: SideLine, index: number)}
	<div
		tabindex="-1"
		data-context={`${row.regionIdx}-${row.slot}`}
		class="flex shrink-0 bg-transparent"
		style:height="{row.height}px"
	>
		<span class="source-gutter sticky left-0 z-1 flex bg-bg">
			<span class="line-no shrink-0 text-right pr-2 text-text-muted select-none"
				>{line.lineNum}</span
			>
			<span class="w-5 shrink-0"></span>
		</span>
		{@render lineText(line, index)}
	</div>
{/snippet}

{#snippet sideRow(row: MergeSideRow, index: number)}
	{@const line = row[side]}
	{#if row.type === "conflict-header"}
		<MergeConflictHeader
			{side}
			{row}
			{resolution}
			disabled={file.saving}
			onshowbase={onshowbase && ((opener) => onshowbase(row, opener))}
		/>
	{:else if row.type === "gap"}
		{@render gap(row)}
	{:else if !line}
		<div class="shrink-0" style:height="{row.height}px"></div>
	{:else if row.type === "conflict-line"}
		{@render conflictLine(row, line, index)}
	{:else}
		{@render contextLine(row, line, index)}
	{/if}
{/snippet}

<section
	class={[
		side === "ours" ? "current-side border-r border-border" : "incoming-side",
		"@container flex min-h-0 min-w-0 flex-1 flex-col",
	]}
	aria-label={name.long}
>
	{@render header()}

	<div
		tabindex="-1"
		{@attach panes.hold(side)}
		bind:clientHeight={null, (height) => panes.resize(height ?? 0)}
		onscroll={() => panes.follow(side)}
		class="flex-1 min-w-0 overflow-auto overscroll-x-none font-mono text-callout"
		data-testid="merge-side-lines"
		use:panes.pan
		style:line-height="{MERGE_LINE_HEIGHT}px"
	>
		{#key file.open?.path}
			<div aria-hidden="true" class="flex h-0 overflow-hidden">
				<span class="line-no shrink-0"></span
				><span class="w-5 shrink-0 mr-1"></span>
				<span
					class="flex-1 min-w-0"
					{@attach side === "ours" && rows.probe}
					bind:clientWidth={null, (width) => rows.resize(side, width ?? 0)}
				></span>
			</div>
			<div
				bind:this={text}
				data-code-selection
				{@attach codeText(() => rows.linesOf(side))}
				style:--code-tab-stop={lineEndTabStop(rows.widest)}
				class:min-w-full={!rows.wraps}
				style:width={rows.wraps
					? undefined
					: `calc(${rows.widest}ch + 18 * var(--u))`}
			>
				<div class="shrink-0" style:height="{itemAt(offsets, top)}px"></div>
				{#each rowsAndGaps(runs, top, offsets) as entry (entry.kind === "gap"
					? entry.key
					: keyOf(itemAt(rows.model.rows, entry.row)))}
					{#if entry.kind === "gap"}
						<div class="shrink-0" style:height="{entry.height}px"></div>
					{:else}
						{@render sideRow(itemAt(rows.model.rows, entry.row), entry.row)}
					{/if}
				{/each}
				<div
					class="shrink-0"
					style:height="{panes.visible.totalHeight - itemAt(offsets, bottom)}px"
				></div>
			</div>
		{/key}
	</div>
</section>

<style>
.gap-row {
	width: 100cqi;
}
.merge-line .source-gutter {
	display: flex;
	background-color: var(--color-bg);
	background-image: linear-gradient(
		var(--merge-line-faint),
		var(--merge-line-faint)
	);
	box-shadow: inset 4px 0 var(--merge-rail-faint);
}
.merge-line[data-taken] .source-gutter {
	background-image: linear-gradient(var(--merge-line-bg), var(--merge-line-bg));
	box-shadow: inset 4px 0 var(--merge-source);
}

@container (max-width: 13rem) {
	.take-side-name {
		display: none;
	}
}
@container merge-sources (max-width: 20rem) {
	.take-all-text {
		display: none;
	}
	.take-all-icon {
		display: inline-flex;
	}
}
.merge-line .icon-add {
	display: none;
}
.merge-line .source-gutter:is(:hover, :focus-within) .icon-add {
	display: inline-flex;
}

.merge-line .icon-remove {
	display: none;
}
.merge-line .source-gutter:is(:hover, :focus-within) .icon-taken {
	display: none;
}
.merge-line .source-gutter:is(:hover, :focus-within) .icon-remove {
	display: inline-flex;
}

.line-no {
	width: calc(12 * var(--u));
}

.current-side {
	--lane: var(--color-merge-current);
	--merge-source: var(--color-merge-current);
	--merge-line-bg: var(--color-merge-current-line);
	--merge-line-faint: var(--color-merge-current-line-faint);
	--merge-rail-faint: var(--color-merge-current-rail-faint);
	--merge-word-bg: var(--color-merge-current-word);
}

.incoming-side {
	--lane: var(--color-merge-incoming);
	--merge-source: var(--color-merge-incoming);
	--merge-line-bg: var(--color-merge-incoming-line);
	--merge-line-faint: var(--color-merge-incoming-line-faint);
	--merge-rail-faint: var(--color-merge-incoming-rail-faint);
	--merge-word-bg: var(--color-merge-incoming-word);
}

.merge-line {
	background: var(--merge-line-faint);
}
.merge-line[data-taken] {
	background: var(--merge-line-bg);
}
</style>
