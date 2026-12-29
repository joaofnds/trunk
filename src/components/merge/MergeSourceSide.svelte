<script lang="ts">
import CheckCheck from "@lucide/svelte/icons/check-check";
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
import Chip, { CHIP_FONTS } from "../../lib/ui/Chip.svelte";
import FoldChevron from "../../lib/ui/FoldChevron.svelte";
import PaneBar from "../../lib/ui/PaneBar.svelte";
import Row from "../../lib/ui/Row.svelte";
import { mountedRuns, rowsAndGaps } from "../../lib/virtual-window.js";
import RefName from "../RefName.svelte";
import MergeConflictHeader from "./MergeConflictHeader.svelte";
import MergeConflictLine from "./MergeConflictLine.svelte";
import MergeLineNumber from "./MergeLineNumber.svelte";
import MergeLineText from "./MergeLineText.svelte";
import TakeSideName from "./TakeSideName.svelte";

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

function keyOf(row: MergeSideRow): string {
	return `${row.regionIndex}:${row.slot}`;
}

function hiddenLabel(count: number): string {
	if (count === 0) return "hidden lines on the other side";

	return plural(count, "hidden line");
}
</script>

{#snippet header()}
	<PaneBar>
		<span class="flex min-w-0 items-center gap-2">
			<span
				class="shrink-0 text-callout font-semibold text-text"
				data-tooltip={name.long}
				>{name.short}</span
			>
			{#if revision}
				<span
					class="flex min-w-0"
					data-tooltip={flattened(revision)}
					data-tooltip-shows="when-cut"
				>
					<Chip variant="label" tone="lane" truncate
						><RefName name={flattened(revision)} font={CHIP_FONTS.lane} /></Chip
					>
				</span>
			{/if}
		</span>
		{#snippet actions()}
			<Button
				size="sm"
				variant={side === "ours" ? "accent" : "incoming"}
				held={file.saving}
				disabled={resolution.conflicts.length === 0}
				onclick={() => resolution.takeAll(side)}
				aria-label="Take All {name.short}"
				tooltip="Take all {name.short}"
			>
				<span class="take-all-text"
					>Take All<TakeSideName name={name.short} /></span
				>
				<span class="take-all-icon hidden"><CheckCheck /></span>
			</Button>
		{/snippet}
	</PaneBar>
{/snippet}

{#snippet gap(row: MergeSideRow & { type: "gap" }, first: boolean)}
	{@const label = hiddenLabel(row.hiddenBySide[side])}
	<div
		class="gap-row sticky left-0 z-1 font-sans"
		style:height="{row.height}px"
	>
		<Row
			variant="divider"
			{first}
			tone="muted"
			aria-label="Expand {label}"
			onclick={(event) => panes.unfold(row, side, event.currentTarget)}
		>
			<FoldChevron open={false} />
			<span class="first-letter:uppercase">{label}</span>
		</Row>
	</div>
{/snippet}

{#snippet lineText(line: SideLine, index: number)}
	<MergeLineText
		{line}
		spans={spans?.[line.lineNumber]}
		{index}
		wraps={rows.wraps}
		wrapped={rows.wrapped}
		{showInvisibles}
	/>
{/snippet}

{#snippet contextLine(row: MergeSideRow, line: SideLine, index: number)}
	<div
		tabindex="-1"
		data-context={`${row.regionIndex}-${row.slot}`}
		class="flex shrink-0 bg-transparent"
		style:height="{row.height}px"
	>
		<span class="sticky left-0 z-1 flex bg-bg">
			<MergeLineNumber number={line.lineNumber} />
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
			first={index === 0}
			{resolution}
			held={file.saving}
			onshowbase={onshowbase && ((opener) => onshowbase(row, opener))}
		/>
	{:else if row.type === "gap"}
		{@render gap(row, index === 0)}
	{:else if !line}
		<div class="shrink-0" style:height="{row.height}px"></div>
	{:else if row.type === "conflict-line"}
		<MergeConflictLine {row} {line} {resolution} disabled={file.saving}>
			{@render lineText(line, index)}
		</MergeConflictLine>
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
		{@attach panes.pan}
		bind:clientHeight={null, (height) => panes.resize(height ?? 0)}
		onscroll={() => panes.follow(side)}
		class="flex-1 min-w-0 overflow-auto overscroll-x-none font-mono text-callout"
		data-testid="merge-side-lines"
		style:line-height="{MERGE_LINE_HEIGHT}px"
	>
		{#key file.open?.path}
			<div aria-hidden="true" class="flex h-0 overflow-hidden">
				<MergeLineNumber /><span class="w-5 shrink-0 mr-1"></span>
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

@container merge-sources (max-width: 20rem) {
	.take-all-text {
		display: none;
	}
	.take-all-icon {
		display: inline-flex;
	}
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
</style>
