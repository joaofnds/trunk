<script lang="ts">
import {
	type BlameColumn,
	type BlameCell as Cell,
	inlineShownLines,
} from "../../lib/blame-column.svelte.js";
import { inlineSide } from "../../lib/blame-target.js";
import { codeClicks } from "../../lib/code-click.js";
import {
	type CodeText,
	codeText,
	type SelectedCode,
} from "../../lib/code-copy.js";
import { codeHovers } from "../../lib/code-hover.js";
import {
	codeKeys,
	inlineCreditKeys,
	type RowLine,
} from "../../lib/code-keys.js";
import { codeSelections } from "../../lib/code-selections.js";
import type { PanelDiffKind } from "../../lib/comment-matching.js";
import type { DiffMatch } from "../../lib/diff-find.js";
import {
	attachRanges,
	buildInlineRows,
	countLines,
	type DiffComposer,
	type DiffRow,
	FIXED_ROW_HEIGHT_VARS,
} from "../../lib/diff-rows.js";
import {
	codeLine,
	gripLabel,
	lineBackground,
	takesNewComment,
} from "../../lib/diff-utils.js";
import type { HunkContext } from "../../lib/hunk-context.svelte.js";
import type { LineAuthor } from "../../lib/line-author.js";
import type { LineCredit } from "../../lib/line-credit.svelte.js";
import { measure } from "../../lib/perf.js";
import type { ThreadEditorSession } from "../../lib/review-editors.svelte.js";
import { FLASH_DURATION } from "../../lib/row-flash.svelte.js";
import { DIFF_ROW_FONT } from "../../lib/row-metrics.js";
import { getScheduler } from "../../lib/scheduler.js";
import type { ThreadFolds } from "../../lib/thread-folds.svelte.js";
import type {
	DiffLine,
	FileDiff,
	ReviewFilter,
	Thread,
} from "../../lib/types.js";
import GutterGrip from "../../lib/ui/GutterGrip.svelte";
import {
	createVirtualizedDiff,
	type DiffListHandle,
	type ReadingAnchor,
	TAB_SIZE,
} from "../../lib/virtualized-diff.svelte.js";
import BlameCell from "./BlameCell.svelte";
import DiffFileHeader from "./DiffFileHeader.svelte";
import { diffLineText } from "./DiffLineText.svelte";
import DiffThreadRow from "./DiffThreadRow.svelte";
import ExactVirtualList from "./ExactVirtualList.svelte";
import HunkActions from "./HunkActions.svelte";
import HunkHeading from "./HunkHeading.svelte";
import RowCredit from "./RowCredit.svelte";
import SelectionActions, {
	type CharactersHistory,
	SELECTION_ACTIONS_CLEARANCE,
	type SelectionActionsPlace,
} from "./SelectionActions.svelte";
import ThreadMarker from "./ThreadMarker.svelte";

interface Props {
	context?: HunkContext;
	activeMatch?: DiffMatch | null;
	fileDiffs: FileDiff[];
	selectedPath: string | null;
	diffKind: PanelDiffKind;
	hunkOperationInFlight: boolean;
	showInvisibles: boolean;
	wordWrap: boolean;
	selectedHunkKey: string | null;
	selectedLineIndices: Set<number>;
	selectedCount: number;
	selectedChangeCount: number;
	isMerge: boolean;
	collapsedFiles: Set<string>;
	onfilecollapsetoggle: (path: string) => void;
	onlineclick: (
		filePath: string,
		hunkIdx: number,
		lineIndex: number,
		hunkLines: DiffLine[],
		e: MouseEvent,
	) => void;
	onlinemousedown: (
		filePath: string,
		hunkIdx: number,
		lineIndex: number,
		hunkLines: DiffLine[],
		e: MouseEvent,
	) => void;
	onstagehunk: (filePath: string, hunkIndex: number) => void;
	onunstagehunk: (filePath: string, hunkIndex: number) => void;
	ondiscardhunk: (filePath: string, hunkIndex: number) => void;
	onstagelines: (filePath: string, hunkIndex: number) => void;
	onunstagelines: (filePath: string, hunkIndex: number) => void;
	ondiscardlines: (filePath: string, hunkIndex: number) => void;
	oncommentlines: (filePath: string, hunkIndex: number) => void;
	oncommenthunk: (filePath: string, hunkIndex: number) => void;
	repoPath?: string;
	takesComments: boolean;
	reviewFilter: ReviewFilter;
	viewComments?: Thread[];
	editorSessionForThread?: (thread: Thread) => ThreadEditorSession;
	/** The open comment composer, drawn under the line its comment ends on. */
	composer?: DiffComposer | null;
	/** Where the viewport opens after a subject or mode change. */
	startAt?: ReadingAnchor | null;
	/** Which threads are folded, shared with the views the diff switches to. */
	folds: ThreadFolds;
	/** Where the selection's actions sit, or null while it shows none. */
	selectionActions: SelectionActionsPlace | null;
	oncommentselection: () => void;
	/** Lists the commits that changed the selected lines. */
	onhistoryselection: () => void;
	/** Follows the characters the text selection holds in a line's code, or
	 *  null where the diff follows none. */
	charactersHistory?: CharactersHistory | null;
	/** Who last changed the line the reader clicks, or null where the diff
	 *  credits no line. */
	credit: LineCredit | null;
	onopencredit: (author: LineAuthor) => void;
	onopenbefore?: (author: LineAuthor) => void;
	/** Who last changed each line of one file, beside its line numbers, or
	 *  null where the diff offers no column. */
	blame?: BlameColumn | null;
	/** Shows the change that last touched a run of the column's lines. */
	onopenchange?: (author: LineAuthor) => void;
}

let {
	activeMatch = null,
	fileDiffs,
	context,
	selectedPath,
	diffKind,
	hunkOperationInFlight,
	showInvisibles,
	wordWrap,
	selectedHunkKey,
	selectedLineIndices,
	selectedCount,
	selectedChangeCount,
	isMerge,
	collapsedFiles,
	onfilecollapsetoggle,
	onlineclick,
	onlinemousedown,
	onstagehunk,
	onunstagehunk,
	ondiscardhunk,
	onstagelines,
	onunstagelines,
	ondiscardlines,
	oncommentlines,
	oncommenthunk,
	repoPath = "",
	takesComments,
	reviewFilter,
	viewComments = [],
	editorSessionForThread,
	composer = null,
	startAt = null,
	folds,
	selectionActions,
	oncommentselection,
	onhistoryselection,
	charactersHistory = null,
	credit,
	onopencredit,
	onopenbefore,
	blame = null,
	onopenchange = () => {},
}: Props = $props();

// Whether a line can take a new comment here, as the hunk's Comment action can.
const commentable = $derived(takesComments && !isMerge);

function inSelection(hunkKey: string, lineIdx: number): boolean {
	return selectedHunkKey === hunkKey && selectedLineIndices.has(lineIdx);
}

let list = $state<DiffListHandle | null>(null);

const baseModel = $derived(
	measure("diff.buildRows", (observation) => {
		observation.attr("lines", countLines(fileDiffs));

		return buildInlineRows(fileDiffs, {
			content: "hunk",
			comments: viewComments,
			reviewFilter,
			collapsed: collapsedFiles,
			// The per-file header bar is the multi-file view's; with one file
			// selected the top bar already shows the path.
			fileHeaders: selectedPath === null,
			tabSize: TAB_SIZE,
			invisibles: showInvisibles,
			composer: composer?.place,
		});
	}),
);
const model = $derived(
	viewComments.length === 0 || reviewFilter === "none"
		? baseModel
		: attachRanges(baseModel),
);

const codeOf: CodeText = (row) => {
	const item = model.rows[row];
	return item?.kind === "line" ? codeLine(item.line) : undefined;
};

function fileAt(path: string): FileDiff | undefined {
	return fileDiffs.find((fd) => fd.path === path);
}

function lineAt(row: number): RowLine | undefined {
	const item = model.rows[row];
	if (item?.kind !== "line") return undefined;

	const file = fileAt(item.path);
	return file && { file, line: item.line };
}

// The stretch of one line's code the text selection holds, once it settles.
let selectedText = $state<SelectedCode>();

function textHistoryAt(row: number): (() => void) | null {
	const at = selectedText?.row === row ? lineAt(row) : undefined;
	if (!at || !selectedText || !charactersHistory) return null;

	return charactersHistory(at.file, at.line, inlineSide(at.line), selectedText);
}

const scheduler = getScheduler();

type LineRow = Extract<DiffRow, { kind: "line" }>;

const NO_CELL: Cell = { kind: "none" };

const blameCells = $derived.by((): Cell[] => {
	const path = blame?.file?.path;
	if (!blame || path === undefined) return [];

	return blame.cells(inlineShownLines(model.rows, path));
});
const topRow = $derived(blame?.file ? (list?.firstWholeIndex() ?? 0) : 0);

function creditRow(row: number) {
	const at = lineAt(row);
	if (at) void credit?.choose(at.file, at.line, inlineSide(at.line));
}

function pointAtRow(row: number) {
	const at = lineAt(row);
	if (at) void credit?.point(at.file, at.line, inlineSide(at.line));
}

const vd = createVirtualizedDiff({
	layout: "inline",
	model: () => model,
	wordWrap: () => wordWrap,
	composer: () => composer?.place,
	list: () => list,
	startAt: () => startAt,
	content: () => "hunk",
	numberColumns: () => 2,
	blameColumn: () => blame?.file != null,
});

export const searchRows = vd.searchRows;
export const revealSearchRow = vd.revealSearchRow;
export const readingLine = vd.readingLine;
export const readingThread = vd.readingThread;
export const isReady = vd.isReady;
export const ordinalOf = vd.ordinalOf;
export const scrollToHunk = vd.scrollToHunk;
export const scrollToLine = vd.scrollToLine;
export const scrollToThread = vd.scrollToThread;
export const scrollToRangeThread = vd.scrollToRangeThread;

export const step = vd.step;
export const position = vd.position;
</script>

{#snippet lineNumbers(line: DiffLine)}
	<span class="gutter-num" data-range-column="Old" style:width={vd.gutterW}
		>{line.old_lineno ?? ""}</span
	><span class="gutter-num" data-range-column="New" style:width={vd.gutterW}
		>{line.new_lineno ?? ""}</span
	>
{/snippet}

{#snippet lineRow(item: LineRow, index: number)}
	{@const line = item.line}
	{@const isSelectable =
		line.origin === "Add" ||
		line.origin === "Delete" ||
		(line.origin === "Context" &&
			commentable &&
			takesNewComment(diffKind, line))}
	{@const hunkKey = `${item.path}-${item.hunkIdx}`}
	{@const isSelected = inSelection(hunkKey, item.lineIdx)}
	{@const lineActions =
		selectionActions?.hunkKey === hunkKey &&
		selectionActions.lineIndex === item.lineIdx
			? selectionActions
			: null}
	{@const textHistory = textHistoryAt(index)}
	{@const file = fileAt(item.path)}
	{@const hunkLines = file?.hunks[item.hunkIdx]?.lines ?? []}
	{@const credited =
		file !== undefined &&
		(credit?.isCurrent(file, line, inlineSide(line)) ?? false)}
	<div
		class="diff-line flex items-start px-2 text-diff-text {line.origin === "Add"
			? "diff-line-add"
			: line.origin === "Delete"
				? "diff-line-delete"
				: "diff-line-context"}"
		class:whitespace-pre-wrap={vd.wrapActive}
		class:whitespace-pre={!vd.wrapActive}
		class:break-all={vd.wrapActive}
		class:break-normal={!vd.wrapActive}
		class:in-selection={isSelected}
		class:selection-first={isSelected &&
			!inSelection(hunkKey, item.lineIdx - 1)}
		class:selection-last={isSelected && !inSelection(hunkKey, item.lineIdx + 1)}
		class:holds-action={lineActions !== null || textHistory !== null}
		class:credited-line={credited}
		style:font-family={DIFF_ROW_FONT.fontFamily}
		style:font-size={DIFF_ROW_FONT.fontSize}
		style:line-height={DIFF_ROW_FONT.lineHeight}
		style:background={lineBackground(line.origin)}
		data-line-path={item.path}
		data-hunk-index={item.hunkIdx}
		data-line-index={item.lineIdx}
		><ThreadMarker
			marker={item.marker}
			width={vd.markerW}
			origin={line.origin}
		/>
		{#if isSelectable}
			<GutterGrip
				aria-label={gripLabel(line)}
				onmousedown={(e) =>
					onlinemousedown(item.path, item.hunkIdx, item.lineIdx, hunkLines, e)}
				onkeydown={(e) => {
					if (e.key === "Enter" || e.key === " ") {
						e.preventDefault();
						onlineclick(
							item.path,
							item.hunkIdx,
							item.lineIdx,
							hunkLines,
							new MouseEvent("click", { shiftKey: e.shiftKey }),
						);
					}
				}}
				>{@render lineNumbers(line)}</GutterGrip
			>
		{:else}
			<span class="inline-flex shrink-0 select-none"
				>{@render lineNumbers(line)}</span
			>
		{/if}<span
			class="diff-line-content select-text cursor-text"
			data-code-line
			data-row={index}
			>{@render diffLineText(
				line,
				showInvisibles,
				activeMatch?.row === index ? activeMatch : null,
			)}</span
		>{#if lineActions || textHistory}
			<SelectionActions
				commentCount={lineActions?.commentCount ?? null}
				history={lineActions?.history ?? false}
				held={lineActions?.held ?? false}
				oncomment={oncommentselection}
				onhistory={onhistoryselection}
				oncharacters={textHistory}
			/>
		{:else if credited && credit}
			<RowCredit {credit} onopen={onopencredit} onbefore={onopenbefore} />
		{/if}</div
	>
{/snippet}

{#snippet diffRow(
	item: DiffRow,
	index: number,
	activeRangeThreadId: string | null,
)}
	{#if item.kind === "line"}
		{#if blame?.file}
			<div class="blamed-row">
				<BlameCell
					column={blame}
					cell={blameCells[index] ?? NO_CELL}
					atTop={index === topRow}
					width={vd.blameW}
					onopen={onopenchange}
				/>{@render lineRow(item, index)}
			</div>
		{:else}
			{@render lineRow(item, index)}
		{/if}
	{:else if item.kind === "hunk-header"}
		{@const hunkKey = `${item.path}-${item.hunkIdx}`}
		{@const hasSelection = selectedHunkKey === hunkKey && selectedCount > 0}
		<fieldset
			class="hunk-toolbar pan-pinned"
			class:hunk-highlight={vd.flashLit(index)}
			aria-label="Actions for {item.header}"
		>
			<HunkHeading
				header={item.header}
				index={item.hunkIdx}
				context={context?.file.path === item.path ? context : undefined}
			/>
			<HunkActions
				path={item.path}
				hunkIdx={item.hunkIdx}
				{diffKind}
				{hasSelection}
				{selectedCount}
				{selectedChangeCount}
				{takesComments}
				{isMerge}
				{hunkOperationInFlight}
				{onstagehunk}
				{onunstagehunk}
				{ondiscardhunk}
				{onstagelines}
				{onunstagelines}
				{ondiscardlines}
				{oncommentlines}
				{oncommenthunk}
			/>
		</fieldset>
	{:else if item.kind === "comment"}
		<div
			class="pan-pinned"
			class:inline-comment-row={item.attachedRanges === undefined}
		>
			<DiffThreadRow
				{item}
				{activeRangeThreadId}
				{repoPath}
				{folds}
				{editorSessionForThread}
			/>
		</div>
	{:else if item.kind === "composer" && composer}
		<div class="inline-composer-row pan-pinned"
			>{@render composer.card("row")}</div
		>
	{:else if item.kind === "file-header"}
		<div class="pan-pinned">
			<DiffFileHeader {item} ontoggle={onfilecollapsetoggle} />
		</div>
	{:else if item.kind === "binary"}
		<div class="binary-row">{item.text}</div>
	{/if}
{/snippet}

<div
	class="hunk-view"
	style:--diff-flash-duration={FLASH_DURATION}
	style:--blame-inset-old={vd.blameW}
	style:--blame-inset-new={vd.blameW}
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
	style:--code-tab-stop={vd.codeTabStop}
	data-code-selection
	{@attach codeText(codeOf)}
	{@attach codeClicks(creditRow)}
	{@attach charactersHistory &&
		codeSelections((selected) => (selectedText = selected))}
	{@attach credit?.enabled && codeHovers(pointAtRow, scheduler)}
	{@attach credit?.enabled &&
		codeKeys(
			inlineCreditKeys({
				credit,
				rowCount: () => model.rows.length,
				lineAt,
				topRow: () => list?.topIndex() ?? 0,
				reveal: (row) => list?.revealIndex(row),
				onopen: onopencredit,
			}),
		)}
	bind:this={vd.pane}
>
	{#if vd.ready}
		<ExactVirtualList
			bind:this={list}
			items={model.rows}
			rangeEdgeAt={vd.rangeEdgeAt}
			heights={vd.heights}
			contentWidth={vd.contentWidth}
			trailingSpace={SELECTION_ACTIONS_CLEARANCE}
			renderItem={diffRow}
		/>
	{/if}

	<div
		class="diff-line metrics-probe"
		bind:this={vd.metricsProbe}
		style:font-family={DIFF_ROW_FONT.fontFamily}
		style:font-size={DIFF_ROW_FONT.fontSize}
		style:line-height={DIFF_ROW_FONT.lineHeight}
	></div>
</div>

<style>
.hunk-view {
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

/* The staging toolbar stays put while a wide file pans horizontally, so the
     buttons never scroll out of reach. Its height is the declared token the row
     model computes offsets from, not whatever the button cluster happens to
     measure. */
.hunk-toolbar {
	background: color-mix(
		in oklch,
		var(--color-info) 6%,
		var(--color-surface-raised)
	);
	display: flex;
	min-inline-size: 0;
	align-items: center;
	gap: var(--space-2);
	padding-inline: var(--space-2);
	height: var(--diff-hunk-header-height);
	box-shadow: inset 0 -1px 0 var(--color-border);
	box-sizing: border-box;
	z-index: 1;
}
.binary-row {
	height: var(--diff-binary-row-height);
	box-sizing: border-box;
	padding: var(--space-2);
	color: var(--color-text-muted);
	font-size: var(--text-callout);
	line-height: var(--text-callout--line-height);
}

.hunk-highlight {
	animation: hunk-flash var(--diff-flash-duration) ease-out;
}
/* Under reduced motion the flash holds its colour and clears at once, so the
   place a jump landed is still marked. */
@media (prefers-reduced-motion: reduce) {
	.hunk-highlight {
		animation-timing-function: step-end;
	}
}
@keyframes hunk-flash {
	0% {
		background-color: var(--color-hunk-flash);
	}
	100% {
		background-color: transparent;
	}
}
/* Change-indicator accent bar: saturated for add/delete, neutral rail for context.
     Every line carries the 3px border so columns stay aligned regardless of origin. */
.diff-line {
	position: relative;
	/* Own stacking context so the z-index:-1 hover overlay below resolves
       against this row (painting over its inline background) instead of slipping
       behind it. */
	isolation: isolate;
	border-left: 3px solid var(--color-border);
}
.diff-line-add {
	border-left-color: var(--color-diff-add);
}

/* Exactly the width the row model counts for a number column, its characters
   plus the gap after them, so every line's code starts at one x whatever its
   number's digit count. */
.gutter-num {
	flex: none;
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

/* Faint full-row tint while hovering a selectable gutter — the affordance that
     the line number, not the code, arms staging. Painted as a z-index:-1 overlay
     so it tints over the inline diff background without hiding it. */
.diff-line:has(:global([data-gutter-grip]:is(:hover, :focus-visible)))::after {
	content: "";
	position: absolute;
	inset: 0;
	z-index: -1;
	background: color-mix(in oklch, var(--color-hover) 60%, transparent);
	pointer-events: none;
}
.diff-line-delete {
	border-left-color: var(--color-diff-delete);
}

.inline-comment-row {
	padding: var(--space-2) var(--space-2) var(--space-2) var(--space-3);
	box-sizing: border-box;
}

/* The composer row holds its declared height, and the card fills it, so the
   height the row model counts is the height drawn. */
.inline-composer-row {
	display: flex;
	height: var(--diff-composer-row-height);
	padding: var(--space-2) var(--space-2) var(--space-2) var(--space-3);
	width: 100cqi;
	box-sizing: border-box;
}

/* The blame column sits outside the line's change rail, which stays against
   the line's numbers and code. */
.blamed-row {
	display: flex;
}
.blamed-row > .diff-line {
	flex: 1;
}
</style>
