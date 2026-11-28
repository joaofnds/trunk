<script lang="ts">
import ChevronLeft from "@lucide/svelte/icons/chevron-left";
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import { onDestroy, type Snippet, untrack } from "svelte";
import { createCoalescedTask } from "../lib/coalesced-task.js";
import { trailingWhitespaceStart } from "../lib/diff-utils.js";
import { safeInvoke } from "../lib/invoke.js";
import type { OutputSeam, OutputSource } from "../lib/merge-parser.js";
import { mergeLineHeight } from "../lib/merge-side-rows.js";
import { availableCharsFor, measureRowMetrics } from "../lib/row-metrics.js";
import { getScheduler } from "../lib/scheduler.js";
import type { MergedSpan } from "../lib/types.js";
import MergeText from "./MergeText.svelte";
import MergeWhitespaceWindow, {
	MARKER_CHUNK,
} from "./MergeWhitespaceWindow.svelte";

interface Props {
	filePath: string;
	text: string;
	readonly: boolean;
	lineHeight: number;
	wordWrap?: boolean;
	showInvisibles?: boolean;
	wrapColumns?: number;
	element?: HTMLElement;
	/** The side each line was taken from, or null for text git merged. Unset,
	 *  as while the output is typed, no line is marked. */
	sources?: readonly OutputSource[] | null;
	/** Where each conflict nothing is taken from sits between the lines. */
	seams?: readonly OutputSeam[];
	/** The choices drawn at one seam, over the output's trailing edge. */
	chooser?: { region: number; content: Snippet } | null;
	oninput: (event: Event, previousStart?: number) => void;
	onscroll: () => void;
}

let {
	filePath,
	text,
	readonly,
	lineHeight,
	wordWrap = false,
	showInvisibles = false,
	wrapColumns = $bindable(0),
	element = $bindable(),
	sources = null,
	seams = [],
	chooser = null,
	oninput,
	onscroll,
}: Props = $props();
type LineSpans = Record<number, MergedSpan[]>;
let paint = $state.raw<{
	path: string;
	lines: string[];
	spans: LineSpans;
} | null>(null);
let previousStart: number | undefined;
let mirror = $state<HTMLPreElement>();
let disposed = false;
let unsupportedPath: string | undefined;

// Keep large edit buffers out of the syntax parser and its span document.
const MAX_PAINT_LENGTH = 128 * 1024;
const MAX_PAINT_LINES = 1000;
// The native textarea normalizes CR and CRLF for display. The merge editor
// keeps the original line endings for saving picks.
let textareaText = $derived(text.replace(/\r\n?/g, "\n"));
let displayText = $derived(text.length <= MAX_PAINT_LENGTH ? textareaText : "");
let lines = $derived(displayText.split("\n", MAX_PAINT_LINES + 1));
let large = $derived(
	text.length > MAX_PAINT_LENGTH || lines.length > MAX_PAINT_LINES,
);
let markers = $derived(showInvisibles && !!text);
// Use the same visible surface from the first plain frame through syntax delivery.
// Oversized, unmarked buffers can be drawn directly by the native textarea.
let useMirror = $derived(!large || markers);
// A buffer short enough to paint gets a gutter of line numbers, drawn in a
// layer under the text that scrolls with it vertically and never sideways.
let gutter = $derived(!large);
let marked = $derived(sources?.length === lines.length ? sources : null);
let scrollTop = $state(0);
let heights = $derived(
	gutter ? lines.map((line) => mergeLineHeight(line, wrapColumns)) : [],
);
let seamTops = $derived.by(() => {
	const tops = new Map<number, number>();
	if (!gutter) return tops;
	let top = 0;
	let next = 0;
	for (const seam of seams) {
		while (next < seam.line && next < heights.length) top += heights[next++];
		tops.set(seam.region, top);
	}
	return tops;
});
let chooserTop = $derived(
	chooser ? (seamTops.get(chooser.region) ?? null) : null,
);
const refresh = createCoalescedTask(getScheduler(), async () => {
	const path = filePath;
	const value = displayText;
	const sourceLines = lines;
	if (
		path === unsupportedPath ||
		!value ||
		sourceLines.length > MAX_PAINT_LINES
	) {
		paint = null;
		return;
	}
	const spans = await safeInvoke<LineSpans | null>("highlight_merge_output", {
		filePath: path,
		text: value,
	});
	if (spans === null) unsupportedPath = path;
	if (!disposed && filePath === path && displayText === value) {
		paint =
			spans && Object.keys(spans).length
				? { path, lines: sourceLines, spans }
				: null;
	}
});
$effect(() => {
	void filePath;
	void displayText;
	untrack(refresh.invalidate);
});
onDestroy(() => {
	disposed = true;
	refresh.dispose();
});

// Keep matching lines painted while the parser catches up. Always draw the
// current text. The reply recomputes multiline syntax in the new context.
let current = $derived.by(() => {
	if (
		paint?.path !== filePath ||
		!displayText ||
		lines.length > MAX_PAINT_LINES
	)
		return null;
	const previous = paint.lines;
	if (previous === lines) return paint.spans;
	const spans: LineSpans = {};
	let first = 0;
	while (first < lines.length && lines[first] === previous[first]) {
		if (paint.spans[first + 1]) spans[first + 1] = paint.spans[first + 1];
		first++;
	}
	let old = previous.length - 1;
	let next = lines.length - 1;
	while (old >= first && next >= first && lines[next] === previous[old]) {
		if (paint.spans[old + 1]) spans[next + 1] = paint.spans[old + 1];
		old--;
		next--;
	}
	return spans;
});

function syncMirror() {
	if (element) scrollTop = element.scrollTop;
	if (mirror && element) {
		mirror.scrollTop = element.scrollTop;
		mirror.scrollLeft = element.scrollLeft;
	}
}
$effect(syncMirror);

$effect(() => {
	const editor = element;
	const container = editor?.parentElement;
	if (!wordWrap || !editor || !container) {
		wrapColumns = 0;
		return;
	}

	const measure = () => {
		const style = getComputedStyle(editor);
		const padding =
			parseFloat(style.paddingLeft) + parseFloat(style.paddingRight);
		wrapColumns = availableCharsFor(
			editor.clientWidth,
			0,
			padding,
			measureRowMetrics(container),
		);
	};
	const observer = new ResizeObserver(measure);
	observer.observe(editor);
	measure();
	return () => observer.disconnect();
});
</script>

{#snippet paintedLines()}
	{#each lines as line, i}
		{@const trailing = markers ? trailingWhitespaceStart(line) : line.length}
		{@const spans = current?.[i + 1] ?? []}
		{#snippet paint(start: number, end: number)}
			{#if spans.length}
				{#each spans.filter(
					(span) => span.end > start && span.start < end,
				) as span}
					{@const from = Math.max(start, span.start)}
					<span class={span.syntax_class}
						><MergeText
							text={line.slice(from, Math.min(end, span.end))}
							showInvisibles={markers}
							trailingStart={trailing - from}
						/></span
					>
				{/each}
			{:else}
				<MergeText
					text={line.slice(start, end)}
					showInvisibles={markers}
					trailingStart={trailing - start}
				/>
			{/if}
		{/snippet}
		{#if i > 0}
			{"\n"}
		{/if}{#if markers && displayText.length > MARKER_CHUNK}
			<MergeWhitespaceWindow text={line} children={paint} />
		{:else}
			{@render paint(0, line.length)}
		{/if}
	{/each}
{/snippet}

<div
	class="merge-output grid flex-1 min-w-0 min-h-0 bg-bg text-text font-mono text-callout"
	style:line-height="{lineHeight}px"
	class:wrapped={wordWrap}
	class:with-gutter={gutter}
>
	{#if gutter}
		<div
			aria-hidden="true"
			class="output-decor pointer-events-none select-none"
		>
			<div style:transform="translateY({-scrollTop}px)">
				{#each lines as _, i}
					{@const source = marked?.[i] ?? null}
					{#each seams.filter((seam) => seam.line === i) as seam (seam.region)}
						<div class="output-seam" data-seam={seam.region}></div>
					{/each}
					<div
						class="output-line"
						class:from-current={source === "ours"}
						class:from-incoming={source === "theirs"}
						data-source={source}
						style:height="{heights[i]}px"
					>
						<span class="output-gutter flex text-text-muted"
							><span class="output-line-no pr-2 text-right">{i + 1}</span
							><span class="output-mark"
								>{#if source === "ours"}
									<ChevronLeft size={12} />
								{:else if source === "theirs"}
									<ChevronRight size={12} />
								{/if}</span
							></span
						>
					</div>
				{/each}
				{#each seams.filter(
					(seam) => seam.line >= lines.length,
				) as seam (seam.region)}
					<div class="output-seam" data-seam={seam.region}></div>
				{/each}
			</div>
		</div>
	{/if}
	{#if useMirror}
		<pre
			bind:this={mirror}
			aria-hidden="true"
			class="pointer-events-none select-none overflow-hidden py-1 px-2"
		>{#if large}<MergeText text={textareaText} showInvisibles={true} />{:else if current || markers}{@render paintedLines()}{:else}{displayText}{/if}{"\u200b"}</pre>
	{/if}
	<textarea
		aria-label="Merge output"
		{readonly}
		bind:this={element}
		value={textareaText}
		wrap={wordWrap ? "soft" : "off"}
		spellcheck="false"
		onbeforeinput={(event) => {
			previousStart = event.currentTarget.selectionStart;
		}}
		oninput={(event) => {
			oninput(event, previousStart);
			previousStart = undefined;
		}}
		onscroll={() => {
			syncMirror();
			onscroll();
		}}
		class="relative w-full h-full resize-none border-none focus-visible:outline-1 focus-visible:-outline-offset-1 focus-visible:outline-accent text-text bg-transparent py-1 px-2"
		class:painted={useMirror}
	></textarea>
	{#if chooser && chooserTop !== null}
		<div
			class="output-chooser font-sans"
			style:top="{chooserTop - scrollTop}px"
		>
			{@render chooser.content()}
		</div>
	{/if}
</div>

<style>
.merge-output {
	--output-gutter: calc(15 * var(--u));
	position: relative;
	grid-template: minmax(0, 1fr) / minmax(0, 1fr);
}
.merge-output > * {
	grid-area: 1 / 1;
	font: inherit;
	tab-size: inherit;
	white-space: pre;
}
.merge-output.wrapped > * {
	white-space: break-spaces;
	word-break: break-all;
}
.merge-output.with-gutter > pre,
.merge-output.with-gutter > textarea {
	padding-inline-start: calc(var(--output-gutter) + var(--space-2));
}
/* The layer under the text: each line's tint and gutter, at the text's own
   padding from the top, moved by the text's vertical scroll. */
.merge-output > .output-decor {
	overflow: hidden;
	padding-block-start: var(--space-1);
	/* The text's preserved whitespace would give the markup between rows a
	   line box of its own and push every row down. */
	white-space: normal;
}
.output-line {
	display: flex;
}
.output-gutter {
	width: var(--output-gutter);
	flex: none;
}
.output-line-no {
	width: calc(10 * var(--u));
}
.output-mark {
	width: calc(5 * var(--u));
	text-align: center;
	color: var(--output-source);
}
.output-mark :global(svg) {
	display: inline;
	vertical-align: middle;
}
/* A line taken from a side wears that side's tint and rail, and a chevron
   that points back to the pane it came from. */
.from-current {
	--output-source: var(--color-merge-current);
	background: var(--color-merge-current-line);
}
.from-incoming {
	--output-source: var(--color-merge-incoming);
	background: var(--color-merge-incoming-line);
}
.from-current .output-gutter,
.from-incoming .output-gutter {
	box-shadow: inset 4px 0 var(--output-source);
}
/* Where a conflict with nothing taken sits, between two lines. */
.output-seam {
	position: relative;
	height: 0;
}
.output-seam::after {
	content: "";
	position: absolute;
	left: var(--output-gutter);
	right: 0;
	top: 0;
	border-top: 1px solid var(--color-warning);
}
.output-chooser {
	position: absolute;
	right: var(--space-2);
	translate: 0 calc(var(--space-1) - 50%);
	z-index: 1;
	white-space: normal;
}
@media (forced-colors: none) {
	textarea.painted {
		color: transparent;
		caret-color: var(--color-text);
	}
}
@media (forced-colors: active) {
	textarea.painted {
		-webkit-text-fill-color: transparent;
	}
	textarea.painted::selection {
		-webkit-text-fill-color: currentColor;
	}
}
</style>
