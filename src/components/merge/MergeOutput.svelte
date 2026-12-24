<script lang="ts">
import type { Snippet } from "svelte";
import { chooserOffset } from "../../lib/merge/merge-chooser-offset.js";
import { OutputLines } from "../../lib/merge/merge-output-lines.svelte.js";
import { OutputSyntax } from "../../lib/merge/merge-output-syntax.svelte.js";
import { columnsAcross } from "../../lib/merge/merge-output-wrap.js";
import type { OutputSeam, OutputSource } from "../../lib/merge/merge-parser.js";
import type { TypedEdit } from "../../lib/merge/merge-resolution.svelte.js";
import { getScheduler } from "../../lib/scheduler.js";
import TextArea, { CODE_INSET } from "../../lib/ui/TextArea.svelte";
import MergeText from "./MergeText.svelte";
import { MARKER_CHUNK } from "./MergeWhitespaceWindow.svelte";
import OutputDecor from "./OutputDecor.svelte";
import OutputPaint from "./OutputPaint.svelte";

interface Props {
	filePath: string;
	text: string;
	readonly: boolean;
	lineHeight: number;
	wordWrap: boolean;
	showInvisibles: boolean;
	wrapColumns: number;
	element: HTMLElement | undefined;
	/** The side each newline-separated line of the text was taken from, or
	 *  null for text git merged. Null in place of the list, as while the output
	 *  is typed, marks no line. */
	sources: readonly OutputSource[] | null;
	/** Where each conflict nothing is taken from sits, by the same lines. */
	seams: readonly OutputSeam[];
	/** The choices drawn at one seam, over the output's trailing edge. */
	chooser: { region: number; content: Snippet<[number]> } | null;
	ontype: (edit: TypedEdit) => void;
	onscroll: () => void;
}

let {
	filePath,
	text,
	readonly,
	lineHeight,
	wordWrap,
	showInvisibles,
	wrapColumns = $bindable(),
	element = $bindable(),
	sources,
	seams,
	chooser,
	ontype,
	onscroll,
}: Props = $props();

const lines = new OutputLines({
	get text() {
		return text;
	},
	get wrapColumns() {
		return wrapColumns;
	},
	get sources() {
		return sources;
	},
	get seams() {
		return seams;
	},
});
const syntax = new OutputSyntax(
	{
		get filePath() {
			return filePath;
		},
		get lines() {
			return lines.painted;
		},
	},
	getScheduler(),
);

let mirror = $state<HTMLPreElement>();
let previousStart: number | undefined;
let scrollTop = $state(0);
let inset = $state(0);
let paneHeight = $state(0);
let chooserHeight = $state(0);

const numbered = $derived(lines.painted !== null);
const markers = $derived(showInvisibles && text !== "");
// Use the same visible surface from the first plain frame through syntax delivery.
// Oversized, unmarked buffers can be drawn directly by the native textarea.
const useMirror = $derived(numbered || markers);
const chooserTop = $derived.by(() => {
	const seamTop =
		chooser === null ? undefined : lines.seamTops.get(chooser.region);
	if (seamTop === undefined) return null;

	return chooserOffset({
		seamTop,
		scrollTop,
		inset,
		height: chooserHeight,
		paneHeight,
	});
});

$effect(syncMirror);

$effect(() => {
	if (element) {
		inset = Number.parseFloat(getComputedStyle(element).paddingTop) || 0;
	}
});

$effect(() => {
	const area = element;
	const container = area?.parentElement;
	if (!wordWrap || !area || !container) {
		wrapColumns = 0;
		return;
	}

	const measure = () => {
		wrapColumns = columnsAcross({ area, container });
	};
	const observer = new ResizeObserver(measure);
	observer.observe(area);
	measure();
	return () => observer.disconnect();
});

function syncMirror() {
	if (!element) return;

	scrollTop = element.scrollTop;
	if (!mirror) return;

	mirror.scrollTop = element.scrollTop;
	mirror.scrollLeft = element.scrollLeft;
}

function place(area: HTMLTextAreaElement) {
	element = area;
	return () => {
		element = undefined;
	};
}

function reportTyped(
	event: Event & { readonly currentTarget: HTMLTextAreaElement },
) {
	const { value, selectionEnd } = event.currentTarget;
	ontype({
		value,
		range:
			previousStart === undefined
				? undefined
				: { start: previousStart, end: selectionEnd },
		inputType: event instanceof InputEvent ? event.inputType : "",
	});
	previousStart = undefined;
}
</script>

<!-- The merged text, typed in a native text area over a painted copy of it,
     with the line numbers and seams in a layer beneath. -->
<div
	class="merge-output grid flex-1 min-w-0 min-h-0 bg-bg text-text font-mono text-callout"
	style:line-height="{lineHeight}px"
	class:wrapped={wordWrap}
	class:with-gutter={numbered}
	bind:clientHeight={paneHeight}
>
	{#if numbered || seams.length}
		<OutputDecor {lines} {seams} {scrollTop} />
	{/if}
	{#if useMirror}
		<pre
			bind:this={mirror}
			aria-hidden="true"
			class={["pointer-events-none select-none overflow-hidden", CODE_INSET]}
		>{#if lines.painted === null}<MergeText text={lines.shown} showInvisibles={true} />{:else if syntax.spans || markers}<OutputPaint lines={lines.painted} spans={syntax.spans} showInvisibles={markers} windowed={markers && lines.shown.length > MARKER_CHUNK} />{:else}{lines.shown}{/if}{"\u200b"}</pre>
	{/if}
	<TextArea
		variant="code"
		fill
		painted={useMirror}
		aria-label="Merge output"
		{readonly}
		{@attach place}
		value={lines.shown}
		wrap={wordWrap ? "soft" : "off"}
		spellcheck="false"
		onbeforeinput={(event) => {
			previousStart = event.currentTarget.selectionStart;
		}}
		oninput={reportTyped}
		onscroll={() => {
			syncMirror();
			onscroll();
		}}
	/>
	{#if chooser && chooserTop !== null}
		<div
			class="output-chooser"
			style:top="{chooserTop}px"
			bind:offsetHeight={chooserHeight}
		>
			{@render chooser.content(chooser.region)}
		</div>
	{/if}
</div>

<style>
.merge-output {
	--output-gutter: calc(15 * var(--u));
	position: relative;
	grid-template: minmax(0, 1fr) / minmax(0, 1fr);
}
/* The gutter keeps a column of its own, so text scrolled sideways never
   slides under the line numbers. */
.merge-output.with-gutter {
	grid-template-columns: var(--output-gutter) minmax(0, 1fr);
}
.merge-output > :global(*) {
	grid-row: 1;
	grid-column: 1 / -1;
	font: inherit;
	tab-size: inherit;
	white-space: pre;
}
.merge-output.wrapped > :global(*) {
	white-space: break-spaces;
	word-break: break-all;
}
/* Positioned, so it paints over the line tints, which are positioned too. */
.merge-output > :global(textarea) {
	position: relative;
}
.merge-output.with-gutter > pre,
.merge-output.with-gutter > :global(textarea) {
	grid-column: 2;
}
/* The text's preserved whitespace would give the markup between the layer's
   rows a line box of its own and push every row down. */
.merge-output > :global(.output-decor) {
	white-space: normal;
}
.output-chooser {
	position: absolute;
	right: var(--space-2);
	z-index: 1;
	font-family: var(--font-sans);
	white-space: normal;
}
</style>
