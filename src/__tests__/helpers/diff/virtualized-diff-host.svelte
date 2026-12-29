<script lang="ts">
import { untrack } from "svelte";
import type { FileDiff, Thread } from "../../../lib/command-replies.js";
import {
	buildInlineRows,
	buildSplitRows,
} from "../../../lib/diff/build-diff-rows.js";
import type { DiffListHandle } from "../../../lib/diff/diff-list-handle.js";
import {
	InlineRowGeometry,
	SplitRowGeometry,
} from "../../../lib/diff/diff-row-geometry.js";
import { VirtualizedDiff } from "../../../lib/diff/virtualized-diff.svelte.js";
import { TAB_SIZE } from "../../../lib/display-columns.js";
import { ALL_THREADS } from "../../../lib/review/review-filter.js";
import { DIFF_LINE_HEIGHT } from "../../../lib/row-metrics.js";

interface Props {
	layout: "inline" | "split";
	file: FileDiff;
	wordWrap: boolean;
	comments?: readonly Thread[];
	list?: DiffListHandle | null;
	numberColumns?: 1 | 2;
	blameColumn?: boolean;
	onready: (virtualized: VirtualizedDiff) => void;
}

const {
	layout,
	file,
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
	tabSize: TAB_SIZE,
	invisibles: false,
	composer: null,
});

const model = $derived(
	layout === "split"
		? buildSplitRows(file, buildOptions)
		: buildInlineRows(file, buildOptions),
);

const geometry = $derived(
	layout === "split"
		? new SplitRowGeometry(model, { blameColumn })
		: new InlineRowGeometry(model, { numberColumns, blameColumn }),
);

const virtualized = new VirtualizedDiff({
	model: () => model,
	geometry: () => geometry,
	wordWrap: () => wordWrap,
	composer: () => null,
	list: () => list,
	startAt: () => null,
	content: () => buildOptions.content,
});

untrack(() => onready(virtualized));
</script>

<div bind:this={virtualized.pane.element}>
	<div
		bind:this={virtualized.pane.probe}
		style:line-height={DIFF_LINE_HEIGHT}
	></div>
</div>
