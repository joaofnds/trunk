<script lang="ts">
import EyeOff from "@lucide/svelte/icons/eye-off";
import type { Snippet } from "svelte";
import type { ReadingAnchor } from "../../lib/diff/diff-reading-place.svelte.js";
import type { BlockSource } from "../../lib/diff/markdown.js";
import { inlineRow, splitSegments } from "../../lib/diff/rendered-blocks.js";
import { RenderedChanges } from "../../lib/diff/rendered-changes.svelte.js";
import { RenderedDiffLoad } from "../../lib/diff/rendered-diff-load.svelte.js";
import { rowUnderComment } from "../../lib/diff/rendered-place.js";
import {
	absentSide,
	hasChanges,
	renderedRows,
} from "../../lib/diff/rendered-rows.js";
import { FLASH_DURATION } from "../../lib/diff/row-flash.svelte.js";
import type { ContentMode } from "../../lib/files/diff-modes.js";
import type { DiffSides } from "../../lib/files/diff-sides.js";
import type { DiffComposer } from "../../lib/review/composer-place.js";
import { getScheduler } from "../../lib/scheduler.js";
import Banner from "../../lib/ui/Banner.svelte";
import Button from "../../lib/ui/Button.svelte";
import PaneMessage from "../../lib/ui/PaneMessage.svelte";
import RenderedBlock from "./RenderedBlock.svelte";
import RenderedSeparator from "./RenderedSeparator.svelte";
import RenderedSplit from "./RenderedSplit.svelte";

interface Props {
	layoutMode: "inline" | "split";
	selectedPath: string;
	oldPath: string | null;
	sides: DiffSides;
	repoPath: string;
	contentMode: ContentMode;
	contextLines: number;
	ignoreWhitespace: boolean;
	whitespaceHidden: boolean;
	wordWrap: boolean;
	startAt: ReadingAnchor | null;
	refreshToken: number;
	composer: (DiffComposer & { footer: Snippet<[DiffComposer["card"]]> }) | null;
	onblockcontextmenu: (event: MouseEvent, source: BlockSource) => void;
}

const {
	layoutMode,
	selectedPath,
	oldPath,
	sides,
	repoPath,
	contentMode,
	contextLines,
	ignoreWhitespace,
	whitespaceHidden,
	wordWrap,
	startAt,
	refreshToken,
	composer,
	onblockcontextmenu,
}: Props = $props();

const scheduler = getScheduler();
const changes = new RenderedChanges(scheduler);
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
const rendersNothing = $derived(diff?.rows.length === 0);
const unmarkedBecause = $derived.by(() => {
	if (!diff || contentMode !== "hunk") return null;

	if (rendersNothing || hasChanges(diff.rows)) return null;

	return diff.whitespaceOnly ? "only-whitespace" : "same-lines";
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
	if (changes.viewport && startAt.renderedTop !== null) {
		changes.viewport.scrollTop = startAt.renderedTop;
	}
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
		<div class="px-4 py-2">{@render composer.card("block")}</div>
	{/if}
{/snippet}

<div class="flex h-full flex-col">
	{#if load.state.kind === "error"}
		<PaneMessage tone="fault" cause={load.state.message}>
			Could not render this diff
			{#snippet actions()}
				<Button onclick={() => load.retry()}>Retry</Button>
			{/snippet}
		</PaneMessage>
	{:else}
		{#if unmarkedBecause === "same-lines"}
			<Banner tone="neutral">
				<span class="min-w-0 flex-1 text-callout text-text"
					>No lines changed</span
				>
			</Banner>
		{:else if unmarkedBecause === "only-whitespace" && !whitespaceHidden}
			<Banner tone="neutral">
				{#snippet icon()}
					<EyeOff aria-hidden="true" />
				{/snippet}
				<span class="min-w-0 flex-1 text-callout text-text"
					>Only whitespace changed, which the rendered view does not show</span
				>
			</Banner>
		{/if}
		<div
			data-testid="rendered-diff"
			class="rendered-diff min-h-0 flex-1 overflow-y-auto bg-bg"
			class:wrap={wordWrap}
			style:--diff-flash-duration={FLASH_DURATION}
			bind:this={changes.viewport}
			onscroll={() => changes.onscroll()}
		>
			{#if load.state.kind === "loading"}
				<PaneMessage tone="busy">Loading diff…</PaneMessage>
			{/if}
			{#if rendersNothing}
				<PaneMessage>This file has nothing to render</PaneMessage>
			{/if}
			{#if diff && layoutMode === "split"}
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
							<div
								data-testid="block-note"
								class="px-4 pb-2 text-small leading-normal tracking-wide text-text-muted italic"
								>{note}</div
							>
						{/if}
						{#if drawn.row === commentRow}
							{@render comment()}
						{/if}
					{/if}
				{/each}
			{/if}
		</div>
	{/if}
	{#if composer && !commentShown}
		{@render composer.footer(composer.card)}
	{/if}
</div>

<style>
.rendered-diff.wrap :global(.markdown-body pre code) {
	width: auto;
	white-space: pre-wrap;
	overflow-wrap: anywhere;
}
</style>
