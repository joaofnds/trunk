<script lang="ts">
// The pane and metrics probe around the model the diff views build. The
// suite reads the view through onready.
import { untrack } from "svelte";
import type { FileDiff, Thread } from "../../lib/command-replies.js";
import {
	buildInlineRows,
	buildSplitRows,
} from "../../lib/diff/build-diff-rows.js";
import type { DiffListHandle } from "../../lib/diff/diff-list-handle.js";
import {
	InlineRowGeometry,
	SplitRowGeometry,
} from "../../lib/diff/diff-row-geometry.js";
import { VirtualizedDiff } from "../../lib/diff/virtualized-diff.svelte.js";
import { TAB_SIZE } from "../../lib/display-columns.js";
import { ALL_THREADS } from "../../lib/review/review-filter.js";
import { DIFF_ROW_FONT } from "../../lib/row-metrics.js";

interface Props {
	layout: "inline" | "split";
	fileDiffs: readonly FileDiff[];
	wordWrap: boolean;
	comments?: readonly Thread[];
	list?: DiffListHandle | null;
	numberColumns?: 1 | 2;
	blameColumn?: boolean;
	onready: (vd: VirtualizedDiff) => void;
}

let {
	layout,
	fileDiffs,
	wordWrap,
	comments = [],
	list = null,
	numberColumns = 2,
	blameColumn = false,
	onready,
}: Props = $props();

const buildOptions = $derived({
	content: "full" as const,
	comments,
	reviewFilter: ALL_THREADS,
	collapsed: new Set<string>(),
	fileHeaders: false,
	tabSize: TAB_SIZE,
	invisibles: false,
	composer: null,
});

const model = $derived(
	layout === "split"
		? buildSplitRows(fileDiffs, buildOptions)
		: buildInlineRows(fileDiffs, buildOptions),
);

const geometry = $derived(
	layout === "split"
		? new SplitRowGeometry(model, blameColumn)
		: new InlineRowGeometry(model, { numberColumns, blameColumn }),
);

const vd = new VirtualizedDiff({
	model: () => model,
	geometry: () => geometry,
	wordWrap: () => wordWrap,
	composer: () => null,
	list: () => list,
	startAt: () => null,
	content: () => buildOptions.content,
});

untrack(() => onready(vd));
</script>

<div bind:this={vd.pane.element}>
	<div
		class="diff-line metrics-probe"
		bind:this={vd.pane.probe}
		style:font-family={DIFF_ROW_FONT.fontFamily}
		style:font-size={DIFF_ROW_FONT.fontSize}
		style:line-height={DIFF_ROW_FONT.lineHeight}
	></div>
</div>
