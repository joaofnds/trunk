<script lang="ts">
import type { Snippet } from "svelte";
import type { ReadingAnchor } from "../../lib/diff/diff-reading-place.svelte.js";
import type { DiffSides } from "../../lib/diff/diff-sides.js";
import { inlineRow, splitSegments } from "../../lib/diff/rendered-blocks.js";
import { RenderedChanges } from "../../lib/diff/rendered-changes.svelte.js";
import { RenderedDiffLoad } from "../../lib/diff/rendered-diff-load.svelte.js";
import { rowUnderComment } from "../../lib/diff/rendered-place.js";
import {
	absentSide,
	hasChanges,
	renderedRows,
} from "../../lib/diff/rendered-rows.js";
import type { BlockSource } from "../../lib/markdown.js";
import type { DiffComposer } from "../../lib/review/composer-place.js";
import { FLASH_DURATION } from "../../lib/row-flash.svelte.js";
import { getScheduler } from "../../lib/scheduler.js";
import { createHorizontalScrollSync } from "../../lib/scroll/scroll-sync.js";
import type { ContentMode } from "../../lib/types.js";
import RenderedBlock from "./RenderedBlock.svelte";
import RenderedSeparator from "./RenderedSeparator.svelte";
import RenderedSplit from "./RenderedSplit.svelte";

interface Props {
	layoutMode: "inline" | "split";
	selectedPath: string;
	/** What a renamed file was called, null for every other status. */
	oldPath: string | null;
	sides: DiffSides;
	repoPath: string;
	contentMode: ContentMode;
	contextLines: number;
	ignoreWhitespace: boolean;
	wordWrap: boolean;
	/** Where the document opens. Applied once per value. */
	startAt?: ReadingAnchor | null;
	/** Changes whenever the repository did. The rebase editor's diff passes
	 *  none, since the commits it shows never change. */
	refreshToken?: number;
	composer?:
		| (DiffComposer & { footer: Snippet<[DiffComposer["card"]]> })
		| null;
	/** Asks for the actions on a block's source lines, from its context menu. */
	onblockcontextmenu?: (event: MouseEvent, source: BlockSource) => void;
}

let {
	layoutMode,
	selectedPath,
	oldPath,
	sides,
	repoPath,
	contentMode,
	contextLines,
	ignoreWhitespace,
	wordWrap,
	startAt = null,
	refreshToken = 0,
	composer = null,
	onblockcontextmenu,
}: Props = $props();

const scheduler = getScheduler();
const changes = new RenderedChanges(scheduler);
const pansTogether = createHorizontalScrollSync();
const load = new RenderedDiffLoad(
	{
		request: () => ({
			repoPath,
			path: selectedPath,
			oldPath,
			before: sides.before,
			after: sides.after,
			ignoreWhitespace,
			contextLines,
		}),
		refreshToken: () => refreshToken,
	},
	scheduler,
);

const diff = $derived(load.state.kind === "rows" ? load.state.diff : null);
const rows = $derived(
	diff ? renderedRows(diff, { contentMode, contextLines }) : [],
);
const unchangedNote = $derived.by(() => {
	if (!diff || contentMode !== "hunk") return null;
	if (diff.rows.length === 0 || hasChanges(diff.rows)) return null;

	return diff.whitespaceOnly
		? "Only whitespace changed, which the rendered view does not show"
		: "No changes";
});

const commentRow = $derived(
	diff && composer?.place.path === selectedPath
		? rowUnderComment(diff, composer.place)
		: undefined,
);
const commentShown = $derived(
	rows.some((drawn) => drawn.kind === "row" && drawn.row === commentRow),
);

$effect.pre(() => {
	void rows;
	void layoutMode;
	void wordWrap;
	changes.reset();
});

let opened: ReadingAnchor | null = null;
$effect(() => {
	if (diff === null || startAt === null || startAt === opened) return;

	opened = startAt;
	if (changes.viewport && startAt.renderedTop != null)
		changes.viewport.scrollTop = startAt.renderedTop;
});

export function scrollTop(): number {
	return changes.viewport?.scrollTop ?? 0;
}

export function step(direction: 1 | -1) {
	changes.step(direction);
}
</script>

{#snippet comment()}
	{#if composer}
		<div class="rendered-composer">{@render composer.card("block")}</div>
	{/if}
{/snippet}

<div class="flex h-full flex-col">
	<div
		class="rendered-diff"
		class:wrap={wordWrap}
		style:--diff-flash-duration={FLASH_DURATION}
		bind:this={changes.viewport}
		onscroll={() => changes.onscroll()}
	>
		<div
			class="rendered-content min-w-full"
			data-prose-selection={layoutMode === "inline" ? "" : undefined}
			class:split={layoutMode === "split"}
			class:w-full={wordWrap || layoutMode === "split"}
			class:w-max={!wordWrap && layoutMode !== "split"}
		>
			{#if unchangedNote}
				<div class="rendered-nochange">{unchangedNote}</div>
			{/if}
			{#if load.state.kind === "error"}
				<div class="rendered-error">{load.state.message}</div>
			{:else if diff && layoutMode === "split"}
				{@const absent = absentSide(diff.rows)}
				{#each splitSegments(rows, contentMode, commentRow) as segment, index}
					{#if segment.kind === "hidden"}
						<RenderedSeparator lines={segment.lines} />
					{:else if segment.kind === "comment"}
						{@render comment()}
					{:else}
						<RenderedSplit
							rows={segment.rows}
							absentSide={absent}
							saysAbsent={index === 0}
							{wordWrap}
							{pansTogether}
							{changes}
							{onblockcontextmenu}
						/>
					{/if}
				{/each}
			{:else}
				{#each rows as drawn}
					{#if drawn.kind === "hidden"}
						<RenderedSeparator lines={drawn.lines} />
					{:else}
						{@const { blocks, note } = inlineRow(drawn.row, contentMode)}
						{#each blocks as block, copy}
							<RenderedBlock
								{block}
								change={copy === 0 ? drawn.change : null}
								{changes}
								oncontextmenu={onblockcontextmenu}
							/>
						{/each}
						{#if note}
							<div class="rendered-fold">{note}</div>
						{/if}
						{#if drawn.row === commentRow}
							{@render comment()}
						{/if}
					{/if}
				{/each}
			{/if}
		</div>
	</div>
	{#if composer && !commentShown}
		{@render composer.footer(composer.card)}
	{/if}
</div>

<style>
.rendered-diff {
	flex: 1;
	min-height: 0;
	container-type: inline-size;
	overflow: auto;
	box-sizing: border-box;
	background: var(--color-bg);
}
.rendered-composer {
	position: sticky;
	left: 0;
	width: 100cqi;
	padding: var(--space-2) var(--space-4);
	white-space: normal;
}
/* The code inside a block follows the word wrap toggle as its prose does. */
.rendered-diff.wrap :global(.markdown-body pre code) {
	white-space: pre-wrap;
	overflow-wrap: anywhere;
}
.rendered-diff:not(.wrap) .rendered-content {
	white-space: nowrap;
}
.rendered-fold {
	padding: 0 var(--space-4) var(--space-2);
	color: var(--color-text-muted);
	font-size: var(--text-small);
	font-style: italic;
	letter-spacing: var(--tracking-wide);
}
.rendered-nochange {
	padding: var(--space-2) var(--space-4);
	background: var(--color-surface);
	color: var(--color-text-muted);
	font-size: var(--text-callout);
	font-style: italic;
	text-align: center;
	border-block-end: 1px solid var(--color-border);
}
.rendered-error {
	padding: var(--space-4);
	color: var(--color-danger);
	font-size: var(--text-body);
	font-style: italic;
}
</style>
