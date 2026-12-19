<script lang="ts">
import { onDestroy, type Snippet, untrack } from "svelte";
import { SvelteMap } from "svelte/reactivity";
import { createCoalescedTask } from "../../lib/coalesced-task.js";
import type { PanelDiffKind } from "../../lib/comment-matching.js";
import { adjacentStop, type StopJump } from "../../lib/diff-nav.js";
import type { DiffComposer } from "../../lib/diff-rows.js";
import { externalLinks } from "../../lib/external-links.js";
import { isTrunkError } from "../../lib/invoke.js";
import {
	type BlockSource,
	type DiffRow,
	type MarkdownDiff,
	renderMarkdownDiff,
	type SourceLineRewrite,
} from "../../lib/markdown.js";
import { type Markup, markup } from "../../lib/markup.js";
import { afterRev, beforeRev } from "../../lib/rev-spec.js";
import { FLASH_DURATION, RowFlash } from "../../lib/row-flash.svelte.js";
import { getScheduler } from "../../lib/scheduler.js";
import { createHorizontalScrollSync } from "../../lib/scroll-sync.js";
import type { CommitDetail } from "../../lib/types.js";

// All split columns pan as one under wrap-off (Source's splitColSync model):
// scrolling any column mirrors its scrollLeft to every other.
const colSync = createHorizontalScrollSync();

// Rendered markdown view of a `.md` diff, projected from one fetch
// (`render_markdown_diff`, both revs). Row semantics derive from the plain-text
// line diff of the two sources — the same diff Source shows — mapped onto blocks.
// Every layout — inline/split × full/hunk — is a pure frontend projection of the
// returned rows; toggling never re-invokes Rust. Split pairs each row's
// before/after cells in one CSS grid row. Inline is a single stream; a changed
// block that merges — a single leaf, or a container built from its after
// skeleton — collapses to ONE block carrying inline `md-word-*` del/ins
// (`mergedHtml`). Code, dense rewrites and structural failures don't merge, and
// show before(red)+after(green) instead.
interface Props {
	layoutMode: "inline" | "split";
	selectedPath: string;
	// Where a renamed file came from, so the before side is read by that name.
	// Null for every other status.
	oldPath: string | null;
	diffKind: PanelDiffKind;
	commitOid: string;
	repoPath: string;
	commitDetail: CommitDetail | null;
	// The compare base's oid, set only for a compare selection. Overrides
	// commitDetail's parent as the before-side rev, so it matches the rev the
	// file list's rename pairing was computed against (TRUNK-163).
	compareBaseOid?: string | null;
	contentMode: "hunk" | "full";
	contextLines: number;
	ignoreWhitespace: boolean;
	wordWrap: boolean;
	// Bumped by the host when the repo changes on disk (RepoView's coalesced
	// repo-changed handler) so a stale preview refetches. Optional: the rebase-
	// mode DiffPanel doesn't thread it (rebase-preview staleness is out of scope).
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
	diffKind,
	commitOid,
	repoPath,
	commitDetail,
	compareBaseOid,
	contentMode,
	contextLines,
	ignoreWhitespace,
	wordWrap,
	refreshToken = 0,
	composer = null,
	onblockcontextmenu,
}: Props = $props();
const scheduler = getScheduler();

// Split columns mount independently, so the DOM order need not be the
// document order of the changes.
const changeRegistry = new SvelteMap<number, HTMLDivElement>();
const changeTargets = $derived(
	[...changeRegistry.entries()].sort(([a], [b]) => a - b),
);
let viewport = $state<HTMLDivElement | null>(null);
let lastJump: StopJump | null = null;
const flash = new RowFlash(scheduler);
onDestroy(() => flash.stop());

function registerChange(node: HTMLDivElement, index: number | null) {
	const put = (i: number | null) => {
		if (i !== null) changeRegistry.set(i, node);
	};
	// During a re-projection a new element can claim the index before the old
	// one unregisters — only ever delete this node's own entry.
	const drop = (i: number | null) => {
		if (i !== null && changeRegistry.get(i) === node) changeRegistry.delete(i);
	};
	put(index);
	return {
		update(next: number | null) {
			drop(index);
			index = next;
			put(index);
		},
		destroy() {
			drop(index);
		},
	};
}

// A block is prose, not a control, so its context menu is a shortcut: the
// keyboard reaches the same lines' history through the source view.
function sourceMenu(node: HTMLDivElement, source: BlockSource) {
	const open = (event: MouseEvent) => onblockcontextmenu?.(event, source);
	node.addEventListener("contextmenu", open);
	return {
		update(next: BlockSource) {
			source = next;
		},
		destroy() {
			node.removeEventListener("contextmenu", open);
		},
	};
}

function viewportOrigin(pane: HTMLDivElement): number {
	return pane.getBoundingClientRect().top + pane.clientTop - pane.scrollTop;
}

function onscroll(e: Event & { currentTarget: HTMLDivElement }) {
	if (lastJump && lastJump.top !== e.currentTarget.scrollTop) lastJump = null;
}

export function step(direction: 1 | -1) {
	const pane = viewport;
	if (!pane) return;

	const origin = viewportOrigin(pane);
	const stops = changeTargets.map(
		([, el]) => el.getBoundingClientRect().top - origin,
	);
	const ordinal = adjacentStop(stops, pane.scrollTop, direction, lastJump);
	if (ordinal < 0) return;

	const [changeIndex] = changeTargets[ordinal];
	pane.scrollTop = stops[ordinal];
	flash.show(changeIndex, changeIndex + 1);
	lastJump = { ordinal, top: pane.scrollTop };
}

type LoadState =
	| { kind: "loading" }
	| {
			kind: "rows";
			request: string;
			diff: MarkdownDiff;
	  }
	| { kind: "error"; request: string; message: string };

const loading = { kind: "loading" } as const;
let settled = $state.raw<LoadState>(loading);

let requested: string | null = null;
let generation = 0;
let active = true;

type RenderArgs = Parameters<typeof renderMarkdownDiff>;
interface PendingLoad {
	args: RenderArgs;
	request: string;
	generation: number;
}

let pendingLoad: PendingLoad | null = null;

async function readRenderedDiff(load: PendingLoad) {
	const isCurrent = () =>
		active && load.generation === generation && load.request === request;

	try {
		const diff = await renderMarkdownDiff(...load.args);
		if (!isCurrent()) return;

		settled = { kind: "rows", request: load.request, diff };
	} catch (error) {
		if (!isCurrent()) return;

		settled = {
			kind: "error",
			request: load.request,
			message: isTrunkError(error)
				? error.message
				: "Failed to render markdown",
		};
	}
}

const renderedRefresh = createCoalescedTask(scheduler, async () => {
	const load = pendingLoad;
	if (load) await readRenderedDiff(load);
});
onDestroy(() => {
	active = false;
	renderedRefresh.dispose();
});

const parentOid = $derived(commitDetail?.parent_oids[0] ?? null);
const renderArgs: RenderArgs = $derived([
	repoPath,
	{ path: selectedPath, oldPath },
	beforeRev(diffKind, parentOid, compareBaseOid),
	afterRev(diffKind, commitOid),
	ignoreWhitespace,
	contextLines,
]);
const request = $derived(JSON.stringify(renderArgs));
// Keep the last matching rows visible through a refresh so the scroller
// keeps its position (TRUNK-127).
const visibleState = $derived(
	settled.kind !== "loading" && settled.request === request ? settled : loading,
);

$effect(() => {
	const args = renderArgs;
	const key = request;
	void refreshToken;

	if (key !== requested) {
		generation += 1;
		requested = key;
	}

	const showing = untrack(() => visibleState.kind);
	if (diffKind === "commit" && showing === "rows") {
		pendingLoad = null;
		return;
	}

	if (untrack(() => settled.kind) === "error") settled = loading;

	pendingLoad = { args, request: key, generation };
	renderedRefresh.request();
});

const diff = $derived(visibleState.kind === "rows" ? visibleState.diff : null);
const rows = $derived(diff?.rows ?? []);
const changedLines = $derived(diff?.changedLines ?? []);
const hasChanges = $derived(rows.some((r) => r.kind !== "unchanged"));

// Hunk mode over an unchanged document renders the full doc (projected keeps all
// rows) plus this note, rather than folding to one blank separator (criterion 4).
// When the sources differ but only in ways the rendered view cannot represent
// (whitespace between blocks), the note says so instead of claiming "No changes".
const showNoChange = $derived(
	contentMode === "hunk" && rows.length > 0 && !hasChanges,
);
const noChangeLabel = $derived(
	diff?.whitespaceOnly
		? "Only whitespace changed, which the rendered view does not show"
		: "No changes",
);

// Which split column is genuinely absent (added file → no before; deleted file →
// no after). The backend returns all-added / all-removed for a `not_found` side,
// so an all-one-kind array is the signal. Split shows one placeholder for that
// column rather than a phantom per row; inline just streams the blocks.
const absentSide = $derived.by((): "before" | "after" | null => {
	if (rows.length === 0) return null;
	if (rows.every((r) => r.kind === "added")) return "before";
	if (rows.every((r) => r.kind === "removed")) return "after";
	return null;
});

type Tint = "unchanged" | "added" | "removed";

// The rows to actually render, after hunk-mode collapse folds runs of unchanged
// blocks into separators. Both inline and split project from this same list, so a
// run collapses identically in either layout — and reads the same `changeIndex`
// (each changed row's document-order position, the ]/[ jump order; null on
// unchanged rows). Full mode (and the no-change case) keeps every row.
type ProjectedRow =
	| { type: "row"; row: DiffRow; changeIndex: number | null }
	| { type: "sep"; count: number };

// An inclusive after-axis source-line range.
type Span = { start: number; end: number };

// Every row's position on the AFTER axis, where all context math runs: a
// removed row has no after side, so it sits at its one-line anchor.
function rowSpan(r: DiffRow): Span {
	if (r.kind === "removed") return { start: r.afterAnchor, end: r.afterAnchor };
	return { start: r.afterStart, end: r.afterEnd };
}

// Edge-to-edge source-line distance from a span to a single line: 1 for the
// line right after/before the span, 0 when the line falls inside it — so
// "within N lines" means exactly Source's N context lines (a line N+1 away is
// outside the window).
function distanceToLine(span: Span, line: number): number {
	if (line > span.end) return line - span.end;
	if (line < span.start) return span.start - line;
	return 0;
}

// A row's distance to the nearest changed source line, or Infinity when no
// line changed at all (an all-unchanged document never reaches this: the
// caller only runs this over `hasChanges` documents).
function distanceToNearestChange(span: Span, changedLines: number[]): number {
	let min = Number.POSITIVE_INFINITY;
	for (const line of changedLines) {
		const d = distanceToLine(span, line);
		if (d < min) min = d;
	}
	return min;
}

// Keep unchanged blocks as context around each change so hunk context matches
// Source's `diff_context_lines`: a row stays iff it has a source line within
// `contextLines` of a changed point — never a changed ROW'S whole span, which
// would pull in every block near any part of a long changed block. The
// changed points are the backend's dirty lines plus each removed row's
// anchor, since a pure deletion marks no after-axis line and would otherwise
// give context on neither side. There is no unconditional neighbour: a row right next
// to a change is kept only because line distance already puts it inside the
// window for any `contextLines >= 0` (TRUNK-144.2). A heading is the one
// exception — it stays whenever a kept row follows it before the next heading,
// so a long edited list under a heading keeps the heading as an orientation
// marker even when the heading itself sits outside the window (João,
// 2026-09-07). A collapsed run at the document edge is dropped entirely (no
// separator, like source hunks); interior runs collapse to a separator
// counting the hidden source lines, gaps between blocks included.
function collapseUnchanged(
	diffRows: DiffRow[],
	contextLines: number,
	changedLines: number[],
): ProjectedRow[] {
	// A pure deletion (nothing inserted in its place) marks no after-axis
	// line dirty — `dirty_lines` only marks the before-axis lines it removed
	// — yet it is still a real edit at the point it sits on the after axis.
	// Its anchor joins the changed-line set so it gives context on both
	// sides, the same as Source centers a deletion hunk on that point.
	const anchors = diffRows
		.filter((r) => r.kind === "removed")
		.map((r) => r.afterAnchor);
	const changedPoints = [...changedLines, ...anchors];
	const keep = diffRows.map(
		(r) =>
			r.kind !== "unchanged" ||
			distanceToNearestChange(rowSpan(r), changedPoints) <= contextLines,
	);

	let followedByKept = false;
	for (let i = diffRows.length - 1; i >= 0; i--) {
		const r = diffRows[i];
		if (r.kind === "unchanged" && r.blockKind === "heading") {
			if (followedByKept) keep[i] = true;
			followedByKept = false;
		} else if (keep[i]) {
			followedByKept = true;
		}
	}

	const out: ProjectedRow[] = [];
	let i = 0;
	while (i < diffRows.length) {
		if (keep[i]) {
			out.push({ type: "row", row: diffRows[i], changeIndex: null });
			i++;
			continue;
		}
		let j = i;
		while (j < diffRows.length && !keep[j]) j++;
		const atEdge = i === 0 || j === diffRows.length;
		if (!atEdge) {
			const count =
				rowSpan(diffRows[j]).start - rowSpan(diffRows[i - 1]).end - 1;
			out.push({ type: "sep", count });
		}
		i = j;
	}
	return out;
}

const projected = $derived.by((): ProjectedRow[] => {
	// Full mode, and the no-change case (criterion 4), show every row: nothing to
	// collapse, and an all-unchanged doc must not fold to one blank separator.
	const base: ProjectedRow[] =
		contentMode !== "hunk" || !hasChanges
			? rows.map(
					(row): ProjectedRow => ({ type: "row", row, changeIndex: null }),
				)
			: collapseUnchanged(rows, contextLines, changedLines);
	let change = 0;
	return base.map(
		(p): ProjectedRow =>
			p.type === "row" && p.row.kind !== "unchanged"
				? { ...p, changeIndex: change++ }
				: p,
	);
});

function renderedSpan(
	start: number,
	end: number,
	rewrite?: SourceLineRewrite,
): Span | null {
	if (!rewrite) return { start, end };
	if (rewrite.kind === "unsupported") return null;
	const { sourceLines, renderedLines } = rewrite;
	return {
		start: start <= sourceLines ? 1 : start - sourceLines + renderedLines,
		end: end <= sourceLines ? renderedLines : end - sourceLines + renderedLines,
	};
}

const composerAfter = $derived.by(() => {
	const place = composer?.place;
	if (!place || place.wholeFile || place.path !== selectedPath) return -1;
	const { side, startLine, endLine } = place;
	const span = renderedSpan(
		startLine,
		endLine,
		side === "Old" ? diff?.beforeLineRewrite : diff?.afterLineRewrite,
	);
	if (span === null) return -1;
	const { start, end } = span;
	const changed = rows.findLast((row) => {
		// A removed row's afterAnchor only positions context around the gap.
		if (side === "Old") {
			if (row.kind === "removed") {
				return row.beforeStart <= end && start <= row.beforeEnd;
			}
			return (
				row.kind === "changed" &&
				row.beforeSpan !== undefined &&
				row.beforeSpan[0] <= end &&
				start <= row.beforeSpan[1]
			);
		}
		return (
			(row.kind === "added" || row.kind === "changed") &&
			row.afterStart <= end &&
			start <= row.afterEnd
		);
	});
	// Unchanged context can sit between the last visible change and
	// a changed blank line. Use context only when the range ends in that block.
	const match =
		changed ??
		(side === "New"
			? rows.findLast(
					(row) =>
						row.kind === "unchanged" &&
						row.afterStart <= end &&
						end <= row.afterEnd,
				)
			: undefined);
	return projected.findIndex((p) => p.type === "row" && p.row === match);
});

$effect.pre(() => {
	void projected;
	void layoutMode;
	void wordWrap;
	lastJump = null;
	flash.stop();
});

// One inline stream item: a tinted block or a collapsed-run separator. Only a
// changed row's FIRST block carries its changeIndex — a two-block changed row
// registers exactly one jump target.
type InlineItem =
	| {
			type: "block";
			tint: Tint;
			html: Markup;
			source: BlockSource;
			changeIndex: number | null;
			wash: boolean;
			// The note under a block whose two sides render the same text: a
			// reflow has nothing to tint, so without this it draws as an
			// untinted block with no reason to be there. Null when it changed
			// visibly and the tints already say so.
			note: string | null;
	  }
	| { type: "sep"; count: number };

// The copy of a changed CONTAINER to render: hunk mode prefers the folded copy
// (unchanged leaves outside the context window dropped, TRUNK-93), full mode
// always shows every leaf. A row with no folded copy — a single-leaf block, or
// a container with nothing to fold — renders its merged copy in both modes.
// What to say under a block whose two sides render the same visible text. Only
// a reflow reaches this: the source lines moved, no rendered word did, so there
// is nothing to tint and the block would otherwise look unchanged for no
// stated reason.
function reflowNote(r: DiffRow & { kind: "changed" }): string | null {
	return r.rendersIdentically ? "Reflowed but renders identically" : null;
}

function mergedCopy(r: DiffRow & { kind: "changed" }): Markup | undefined {
	if (contentMode === "hunk" && r.hunkMergedHtml?.markup)
		return r.hunkMergedHtml;
	return r.mergedHtml;
}

function afterSource(r: { afterStart: number; afterEnd: number }): BlockSource {
	return { side: "new", first: r.afterStart, last: r.afterEnd };
}

function beforeSource(start: number, end: number): BlockSource {
	return { side: "old", first: start, last: end };
}

const inlineItems = $derived.by(() =>
	projected.map((p): InlineItem[] => {
		if (p.type === "sep") return [p];
		const r = p.row;
		const changeIndex = p.changeIndex;
		if (r.kind === "unchanged")
			return [
				{
					type: "block",
					tint: "unchanged",
					html: r.html,
					source: afterSource(r),
					changeIndex: null,
					wash: true,
					note: null,
				},
			];
		if (r.kind === "added")
			return [
				{
					type: "block",
					tint: "added",
					html: r.html,
					source: afterSource(r),
					changeIndex,
					wash: true,
					note: null,
				},
			];
		if (r.kind === "removed")
			return [
				{
					type: "block",
					tint: "removed",
					html: r.html,
					source: beforeSource(r.beforeStart, r.beforeEnd),
					changeIndex,
					wash: true,
					note: null,
				},
			];
		// The suggestion-mode copy: ONE block carrying del/ins marks and
		// red/green leaves together. A block with no merged copy (code, dense
		// rewrite, structural failure) falls through to the before/after pair.
		const merged = mergedCopy(r);
		if (merged?.markup)
			return [
				{
					type: "block",
					tint: "unchanged",
					html: merged,
					source: afterSource(r),
					changeIndex,
					wash: true,
					note: reflowNote(r),
				},
			];
		// changed without a merge (code / dense rewrite / structural failure):
		// mirror Source —
		// the removed before-block, then the added after-block. A row whose leaves
		// are tinted already points at the change, so it keeps the rail and drops
		// the background; one with nothing to point at needs the full wash.
		const wash = !r.hasTints;
		return [
			{
				type: "block",
				tint: "removed",
				html: r.beforeHtml,
				source: beforeSource(...r.beforeSpan),
				changeIndex,
				wash,
				note: null,
			},
			{
				type: "block",
				tint: "added",
				html: r.afterHtml,
				source: afterSource(r),
				changeIndex: null,
				wash,
				note: reflowNote(r),
			},
		];
	}),
);

// One split row: a before cell + an after cell (either may be a phantom where
// that side has no block). Rows group into RUNS between separators; each run
// renders as ONE column pair (Source's d1c299f model — scroll containers at the
// column level, never per row, so short rows pan with the run's shared plane).
type SplitCell = {
	tint: Tint;
	html: Markup;
	source: BlockSource;
	wash: boolean;
} | null;
type SplitRow = {
	left: SplitCell;
	right: SplitCell;
	changeIndex: number | null;
};
type SplitSegment =
	| { type: "run"; rows: SplitRow[] }
	| { type: "sep"; count: number }
	| { type: "composer" };

function toSplitRow(r: DiffRow, changeIndex: number | null): SplitRow {
	if (r.kind === "unchanged")
		return {
			left: {
				tint: "unchanged",
				html: r.html,
				source: afterSource(r),
				wash: true,
			},
			right: {
				tint: "unchanged",
				html: r.html,
				source: afterSource(r),
				wash: true,
			},
			changeIndex,
		};
	if (r.kind === "added")
		return {
			left: null,
			right: {
				tint: "added",
				html: r.html,
				source: afterSource(r),
				wash: true,
			},
			changeIndex,
		};
	if (r.kind === "removed")
		return {
			left: {
				tint: "removed",
				html: r.html,
				source: beforeSource(r.beforeStart, r.beforeEnd),
				wash: true,
			},
			right: null,
			changeIndex,
		};
	// changed: the before copy on the left, the after on the right, each marking
	// its own side of the change, `md-word-*` del/ins through the block and leaf
	// tints inside a container. The wash goes only where neither fragment marks
	// anything, and is then the only thing saying the row changed. In hunk mode a
	// container uses its folded column fragments, so both columns hide the same
	// leaves and stay row-aligned (TRUNK-93).
	const wash = !r.hasTints;
	const columns =
		contentMode === "hunk" &&
		r.hunkBeforeHtml?.markup &&
		r.hunkAfterHtml?.markup
			? { before: r.hunkBeforeHtml, after: r.hunkAfterHtml }
			: { before: r.beforeHtml, after: r.afterHtml };
	return {
		left: {
			tint: "removed",
			html: columns.before,
			source: beforeSource(...r.beforeSpan),
			wash,
		},
		right: {
			tint: "added",
			html: columns.after,
			source: afterSource(r),
			wash,
		},
		changeIndex,
	};
}

// The jump target registers on the row's first content-bearing cell: the left
// (before) side when it exists, otherwise the right (an added row's left cell
// is a phantom).
function cellChangeIndex(row: SplitRow, side: "left" | "right"): number | null {
	if (row.changeIndex === null) return null;
	const registerSide = row.left !== null ? "left" : "right";
	return side === registerSide ? row.changeIndex : null;
}

const splitSegments = $derived.by((): SplitSegment[] => {
	const segments: SplitSegment[] = [];
	let run: SplitRow[] = [];
	for (const [index, p] of projected.entries()) {
		if (p.type === "sep") {
			if (run.length > 0) segments.push({ type: "run", rows: run });
			run = [];
			segments.push(p);
			continue;
		}
		run.push(toSplitRow(p.row, p.changeIndex));
		if (index === composerAfter) {
			segments.push({ type: "run", rows: run }, { type: "composer" });
			run = [];
		}
	}
	if (run.length > 0) segments.push({ type: "run", rows: run });
	return segments;
});

// Equalize each row pair's height across the two column stacks: cells sit in
// separate scrollers, so CSS alone cannot align them. Observes each cell's
// natural content (the inner .markdown-body — NOT the flex-stretched block, so
// setting the cell height can never re-trigger the observer) and sets both
// cells of a pair to the taller side.
function rowHeights(node: HTMLElement, rows: readonly SplitRow[] | null) {
	let observer: ResizeObserver | null = null;

	function cellsOf(side: "left" | "right"): HTMLElement[] {
		return [
			...node.querySelectorAll(`.split-cell[data-side="${side}"]`),
		].filter((el): el is HTMLElement => el instanceof HTMLElement);
	}

	function naturalHeight(cell: HTMLElement): number {
		const content = cell.querySelector(".markdown-body");
		const block = cell.querySelector(".rendered-block");
		if (!(content instanceof HTMLElement) || !(block instanceof HTMLElement))
			return 0;
		const style = getComputedStyle(block);
		return (
			content.offsetHeight +
			Number.parseFloat(style.paddingTop) +
			Number.parseFloat(style.paddingBottom)
		);
	}

	function equalize() {
		const left = cellsOf("left");
		const right = cellsOf("right");
		for (let i = 0; i < left.length; i++) {
			const h = Math.max(naturalHeight(left[i]), naturalHeight(right[i]));
			left[i].style.height = `${h}px`;
			right[i].style.height = `${h}px`;
		}
	}

	function observe(rows: readonly SplitRow[] | null) {
		observer?.disconnect();
		if (rows === null) {
			if (observer) {
				for (const cell of node.querySelectorAll<HTMLElement>(".split-cell")) {
					cell.style.height = "";
				}
			}
			observer = null;
			return;
		}
		observer = new ResizeObserver(equalize);
		for (const content of node.querySelectorAll(".split-cell .markdown-body")) {
			observer.observe(content);
		}
		equalize();
	}

	observe(rows);
	return {
		update(next: readonly SplitRow[] | null) {
			observe(next);
		},
		destroy() {
			observer?.disconnect();
		},
	};
}
</script>

{#snippet block(
	tint: Tint,
	html: Markup,
	source: BlockSource,
	changeIndex: number | null = null,
	wash = true,
)}
	<!-- Tint (bg + rail) on the outer wrapper; the prose lives in an inner
       .markdown-body so the height equalizer can observe natural content
       height while the wrapper flex-stretches to the row height. `no-wash`
       keeps the rail and drops the background, for a row whose own leaf tints
       already mark the change. -->
	<div
		class="rendered-block"
		class:md-added={tint === "added"}
		class:md-removed={tint === "removed"}
		class:no-wash={!wash}
		class:hunk-highlight={changeIndex !== null && flash.lit(changeIndex)}
		use:externalLinks
		use:registerChange={changeIndex}
		use:sourceMenu={source}
		><div class="markdown-body">{@html markup(html)}</div></div
	>
{/snippet}

{#snippet separator(count: number)}
	<div class="rendered-sep">
		<span class="rendered-sep-label"
			>{`${count} line${count === 1 ? "" : "s"} hidden`}</span
		>
	</div>
{/snippet}

{#snippet cell(
	side: "left" | "right",
	c: SplitCell,
	changeIndex: number | null = null,
)}
	{#if c}
		<div class="split-cell" data-side={side}>
			{@render block(c.tint, c.html, c.source, changeIndex, c.wash)}
		</div>
	{:else}
		<div class="split-cell rendered-phantom" data-side={side}></div>
	{/if}
{/snippet}

{#snippet columnStack(rows: SplitRow[], side: "left" | "right")}
	<!-- ONE hidden-scrollbar horizontal scroller per column per run (Source's
       .split-column, d1c299f): every row of the run stacks inside the same
       max-content wrapper, so short rows pan on the run's shared plane and
       tints span the full scrolled width. -->
	<div class="split-column" use:colSync>
		<div
			class="split-col-content min-w-full"
			data-prose-selection
			class:w-full={wordWrap}
			class:w-max={!wordWrap}
		>
			{#each rows as row}
				{@render cell(
					side,
					side === "left" ? row.left : row.right,
					cellChangeIndex(row, side),
				)}
			{/each}
		</div>
	</div>
{/snippet}

{#snippet blockComposer()}
	{#if composer}
		<div class="rendered-composer">{@render composer.card("block")}</div>
	{/if}
{/snippet}

{#snippet missingColumn(label: boolean)}
	<div class="split-column" class:rendered-note={label}>
		{#if label}
			Not present at this revision
		{/if}
	</div>
{/snippet}

<div class="flex h-full flex-col">
	<div
		class="rendered-diff"
		class:wrap={wordWrap}
		style:--diff-flash-duration={FLASH_DURATION}
		bind:this={viewport}
		{onscroll}
	>
		<!-- ONE shared content wrapper sized by the wrap toggle (Source's HunkView
	       pattern): at max-content every inline block, tint, and separator spans the
	       same scrolled width. In split the outer wrapper never widens — panning
	       lives inside the per-row columns. -->
		<div
			class="rendered-content min-w-full"
			data-prose-selection={layoutMode === "inline" ? "" : undefined}
			class:split={layoutMode === "split"}
			class:w-full={wordWrap || layoutMode === "split"}
			class:w-max={!wordWrap && layoutMode !== "split"}
		>
			{#if showNoChange}
				<div class="rendered-nochange">{noChangeLabel}</div>
			{/if}
			{#if visibleState.kind === "error"}
				<div class="rendered-note rendered-error">{visibleState.message}</div>
			{:else if visibleState.kind === "loading"}
				<div class="rendered-block"></div>
			{:else if layoutMode === "split"}
				{#each splitSegments as segment, index}
					{#if segment.type === "sep"}
						{@render separator(segment.count)}
					{:else if segment.type === "composer"}
						{@render blockComposer()}
					{:else}
						<div
							class="split-columns"
							use:rowHeights={absentSide ? null : segment.rows}
						>
							{#if absentSide === "before"}
								{@render missingColumn(index === 0)}
							{:else}
								{@render columnStack(segment.rows, "left")}
							{/if}
							{#if absentSide === "after"}
								{@render missingColumn(index === 0)}
							{:else}
								{@render columnStack(segment.rows, "right")}
							{/if}
						</div>
					{/if}
				{/each}
			{:else}
				{#each inlineItems as items, index}
					{#each items as item}
						{#if item.type === "sep"}
							{@render separator(item.count)}
						{:else}
							{@render block(
								item.tint,
								item.html,
								item.source,
								item.changeIndex,
								item.wash,
							)}
							{#if item.note}
								<div class="rendered-fold">{item.note}</div>
							{/if}
						{/if}
					{/each}
					{#if index === composerAfter}
						{@render blockComposer()}
					{/if}
				{/each}
			{/if}
		</div>
	</div>
	{#if composer && composerAfter === -1}
		{@render composer.footer(composer.card)}
	{/if}
</div>

<style>
/* Single outer scroller: vertical scroll needs no JS sync, and in split the
     grid rows align both columns structurally. */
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
/* One flex pair per DiffRow (Source's .split-columns): the row's height is
     max(left, right) via flex stretch, so variable-height blocks stay row-aligned
     without a shared grid. */
.split-columns {
	display: flex;
}
/* Half-panel column that pans horizontally on its own (scrollbars hidden,
     panning synced across all columns) — Source's .split-column verbatim. This is
     what keeps split at panel width under wrap-off instead of widening 2×. */
.split-column {
	flex: 1;
	min-width: 0;
	overflow-x: auto;
	overscroll-behavior-x: none;
	scrollbar-width: none;
	background: var(--color-bg);
}
.split-column:first-child {
	border-right: 1px solid var(--color-border);
}
/* No overflow here: any non-visible overflow on one axis forces the other to
     compute non-visible too, turning the block into a scroll container whose grid
     row can then collapse below its content and clip it. Blocks flow at natural
     height so each grid row is max(left, right); wide children (code fences,
     tables, images) self-contain via their own overflow in app.css. min-width:0
     lets a wide <pre>'s internal scroller work without stretching the 1fr track.
     NO background here: this scoped rule outranks the global .md-added/.md-removed
     tints (app.css), so an opaque bg-0 would swallow them — the regression that
     left only the 3px rail visible. Untinted blocks show the pane's bg-0.
     Padding-only box: rowHeights reconstructs each cell as markdown-body height
     + this padding — a border or margin here silently breaks row equalization. */
.rendered-block {
	--md-prose-inset: var(--space-4);
	padding: var(--space-2) var(--md-prose-inset);
	min-width: 0;
}
.hunk-highlight {
	animation: hunk-flash var(--diff-flash-duration) ease-out;
}
@media (prefers-reduced-motion: reduce) {
	.hunk-highlight {
		animation-timing-function: step-end;
	}
}
@keyframes hunk-flash {
	from {
		background-color: var(--color-hunk-flash);
	}
}
/* The 16px browser default reads oversized against the app's chrome.
     Heading/code sizes are em-based and scale with it. */
.rendered-block > :global(.markdown-body) {
	font-size: var(--text-body);
}
/* The toolbar's word-wrap toggle, mirroring Source's semantics (HunkView:
     pre-wrap + 100% when on, pre + max-content when off).
     ON: prose wraps natively; code fences flip from their pre scroller to
     pre-wrap. :global reaches the {@html}-injected fragment Svelte scoping can't. */
.rendered-diff.wrap :global(.markdown-body pre code) {
	white-space: pre-wrap;
	overflow-wrap: anywhere;
}
/* OFF: nothing wraps — nowrap inherits into the injected prose (a paragraph is
     one long line; `pre code` keeps its explicit white-space:pre). The shared
     wrapper's max-content width makes every block span the widest line; the
     outer .rendered-diff scroller pans horizontally, like Source. */
.rendered-diff:not(.wrap) .rendered-content {
	white-space: nowrap;
}
/* One row's slot in a column stack. Explicit height comes from the
     rowHeights equalizer (max of the pair); the block flex-stretches into it
     so its tint fills the whole row slot. */
.split-cell {
	display: flex;
	flex-direction: column;
}
.split-cell > .rendered-block {
	flex: 1;
}
/* The empty counterpart cell of an added/removed block: same equalized
     height, carries no content. */
.split-cell.rendered-phantom {
	background: var(--color-diff-phantom-bg);
}
/* A collapsed run of unchanged blocks: a full-width sibling of the .split-columns
     rows in split, a plain block inline. A centered count flanked by hairline
     rules, so the fold reads as a seam in the content rather than a boxed-in
     banner. Non-expandable, matching Source (criterion 12). */
.rendered-sep {
	display: flex;
	align-items: center;
	gap: var(--space-3);
	padding: var(--space-3) var(--space-4);
	background: var(--color-bg);
}
.rendered-sep::before,
.rendered-sep::after {
	content: "";
	flex: 1;
	height: 1px;
	background: var(--color-border);
}
/* The reflow note: a block whose two sides render the same visible text,
     drawn as a sibling div under the block. Muted and indented to the
     block's own padding, so it reads as a footnote rather than a divider. */
.rendered-fold {
	padding: 0 var(--space-4) var(--space-2);
	color: var(--color-text-muted);
	font-size: var(--text-small);
	font-style: italic;
	letter-spacing: var(--tracking-wide);
}
/* The backend's per-gap fold note (TRUNK-144.4): a real `<li>`/`<tr>` the
     fold spliced into the folded fragment itself, so it sits inside the
     list/table it hid items from rather than after it. `:global` reaches
     past scoping into the `{@html}`-injected markdown body. */
:global(.markdown-body .rendered-fold-note) {
	color: var(--color-text-muted);
	font-size: var(--text-small);
	font-style: italic;
	letter-spacing: var(--tracking-wide);
}
/* A list note carries no bullet — it reports a gap, not an item. */
:global(.markdown-body li.rendered-fold-note) {
	list-style: none;
}
/* A table note's cell already spans every column (backend-set colspan);
     center it so the row reads as a seam rather than a left-aligned label. */
:global(.markdown-body tr.rendered-fold-note td) {
	text-align: center;
}
.rendered-sep-label {
	color: var(--color-text-muted);
	font-size: var(--text-small);
	letter-spacing: var(--tracking-wide);
	white-space: nowrap;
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
.rendered-note {
	padding: var(--space-4);
	color: var(--color-text-muted);
	font-size: var(--text-body);
	font-style: italic;
}
.rendered-error {
	color: var(--color-danger);
}
</style>
