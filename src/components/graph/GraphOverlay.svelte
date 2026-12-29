<script lang="ts" module>
let drawn = 0;
</script>

<script lang="ts">
import { buildGraphData } from "../../lib/graph/active-lanes.js";
import type { ColumnPans } from "../../lib/graph/column-pans.svelte.js";
import { graphBand, heldDotX } from "../../lib/graph/graph-band.js";
import type { GraphColumns } from "../../lib/graph/graph-columns.svelte.js";
import {
	COLUMN_PADDING_X,
	PILL_HEIGHT,
	TABLE_INSET_X,
} from "../../lib/graph/graph-constants.js";
import { laneRefForRow } from "../../lib/graph/lane-ref.js";
import {
	buildOverlayPaths,
	makePathContext,
} from "../../lib/graph/overlay-paths.js";
import { getVisibleOverlayElements } from "../../lib/graph/overlay-visible.js";
import {
	buildRefPills,
	type OverlayRefPill,
	refPill,
} from "../../lib/graph/ref-pill-data.js";
import { type GraphRow, WipRow } from "../../lib/graph/wip-row.js";
import { createOwnedTimer } from "../../lib/owned-timer.js";
import type { RefPointer } from "../../lib/refs/ref-menu.js";
import { measureTextWidth } from "../../lib/text-measure.js";
import GraphLanes from "./GraphLanes.svelte";
import RefPill from "./RefPill.svelte";
import RefPillFullName from "./RefPillFullName.svelte";
import RefPillList from "./RefPillList.svelte";

interface Props {
	rows: readonly GraphRow[];
	columns: GraphColumns;
	pans: ColumnPans;
	/** At a page zoom other than 100%, this differs from the stylesheet's
	 *  height by a fraction of a pixel, which over thousands of rows would
	 *  draw the graph away from them. */
	rowHeight: number;
	height: number;
	firstRow: number;
	lastRow: number;
	hoveredRow: number | null;
	dimmed: boolean;
	pointer: RefPointer;
}

const {
	rows,
	columns,
	pans,
	rowHeight,
	height,
	firstRow,
	lastRow,
	hoveredRow,
	dimmed,
	pointer,
}: Props = $props();

/** Every open repository keeps its graph mounted, so an id used in two of
 *  them resolves to whichever came first. `$props.id()` also counts the other
 *  components that ask for one, and the goldens hold this number. */
drawn += 1;
const scope = `g${drawn}`;
const HOVER_LINGER_MS = 50;

const geometry = $derived(makePathContext(rowHeight));
const graph = $derived(buildGraphData(rows));
const paths = $derived(buildOverlayPaths(graph, rowHeight));
const pillColumn = $derived({
	width: columns.refWidth,
	measure: measureTextWidth,
	rowHeight,
});
const pills = $derived(buildRefPills(graph.nodes, rows, pillColumn));
const visible = $derived(
	getVisibleOverlayElements(
		{ paths, dots: graph.nodes, pills },
		{ first: firstRow, last: lastRow },
	),
);

const band = $derived(
	graphBand({
		columnWidth: columns.graphWidth,
		lanesWidth: pans.lanesWidth,
		pannedX: pans.graphOffset,
	}),
);
const bandX = $derived(columns.graphStart + COLUMN_PADDING_X);

const ghostPill = $derived.by(() => {
	if (hoveredRow === null) return undefined;

	const row = rows[hoveredRow];
	const node = graph.nodes[hoveredRow];
	const laneRef = laneRefForRow(rows, hoveredRow);
	if (!row || !node || !laneRef) return undefined;

	if (row instanceof WipRow || row.refs.length > 0) return undefined;

	return { ...refPill(node, [laneRef], pillColumn), isGhost: true };
});
const shownPills = $derived(
	ghostPill ? [...visible.pills, ghostPill] : visible.pills,
);

let openPill = $state.raw<OverlayRefPill | null>(null);
const closing = createOwnedTimer();

function enterPill(pill: OverlayRefPill) {
	closing.cancel();
	if (
		pill.allRefs.length > 1 ||
		pill.truncatedLabel !== pill.primary.short_name
	) {
		openPill = pill;
	}
}

function leavePill() {
	closing.arm(closePill, HOVER_LINGER_MS);
}

function keepPill() {
	closing.cancel();
}

function closePill() {
	openPill = null;
}
</script>

<div
	class="absolute inset-y-0 pointer-events-none"
	style:inset-inline="{TABLE_INSET_X}px"
>
	<svg
		role="presentation"
		class="absolute top-0 left-0 pointer-events-none z-1"
		class:search-dim={dimmed}
		width={columns.graphStart + Math.max(columns.graphWidth, pans.lanesWidth)}
		{height}
	>
		{#if columns.visible.graph}
			<GraphLanes
				paths={visible.paths}
				dots={visible.dots}
				{geometry}
				{band}
				x={bandX}
				{height}
				idSuffix={scope}
			/>
		{/if}
		{#if columns.visible.ref}
			<g class="overlay-pills">
				<clipPath id="ref-clip-{scope}">
					<rect
						x="0"
						y="0"
						width={Math.max(0, columns.graphStart - COLUMN_PADDING_X)}
						{height}
					/>
				</clipPath>
				{#each shownPills as pill}
					<RefPill
						{pill}
						dotX={columns.visible.graph
							? bandX + heldDotX(pill.dotCx, band)
							: undefined}
						clip="url(#ref-clip-{scope})"
						{pointer}
						onenter={() => enterPill(pill)}
						onleave={leavePill}
					/>
				{/each}
			</g>
		{/if}
	</svg>
	{#if openPill && columns.visible.ref}
		<div
			class="absolute z-pane pointer-events-auto"
			style:left="{openPill.x}px"
			style:top="{openPill.centerY - PILL_HEIGHT / 2}px"
		>
			{#if openPill.allRefs.length > 1}
				<RefPillList
					refs={openPill.allRefs}
					{pointer}
					onenter={keepPill}
					onleave={closePill}
				/>
			{:else}
				<RefPillFullName
					pill={openPill}
					{pointer}
					onenter={keepPill}
					onleave={closePill}
				/>
			{/if}
		</div>
	{/if}
</div>

<style>
.search-dim {
	opacity: var(--opacity-passed-by);
}
</style>
