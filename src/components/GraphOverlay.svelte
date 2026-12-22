<script lang="ts">
import { buildGraphData } from "../lib/active-lanes.js";
import type { ColumnPans } from "../lib/column-pans.svelte.js";
import type { GraphCommit } from "../lib/command-replies.js";
import { graphBand, heldDotX } from "../lib/graph-band.js";
import type { GraphColumns } from "../lib/graph-columns.svelte.js";
import {
	COLUMN_PADDING_X,
	DEFAULT_GRAPH_SETTINGS,
	nextGraphInstanceId,
	PILL_HEIGHT,
	TABLE_INSET_X,
} from "../lib/graph-constants.js";
import { laneRefForRow } from "../lib/lane-ref.js";
import { buildOverlayPaths, makePathContext } from "../lib/overlay-paths.js";
import { getVisibleOverlayElements } from "../lib/overlay-visible.js";
import { createOwnedTimer } from "../lib/owned-timer.js";
import type { RefPointer } from "../lib/ref-menu.js";
import { buildRefPillData } from "../lib/ref-pill-data.js";
import { measureTextWidth } from "../lib/text-measure.js";
import type { OverlayRefPill } from "../lib/types.js";
import GraphLanes from "./GraphLanes.svelte";
import RefPill from "./RefPill.svelte";
import RefPillFullName from "./RefPillFullName.svelte";
import RefPillList from "./RefPillList.svelte";

interface Props {
	rows: GraphCommit[];
	laneCount: number;
	columns: GraphColumns;
	pans: ColumnPans;
	/** The height the list lays a row out in. At a page zoom other than 100%, it
	 *  differs from the one the stylesheet asks for by a fraction of a pixel, which
	 *  over thousands of rows would draw the graph away from them. */
	rowHeight: number;
	height: number;
	/** The rows the list has mounted, the last one included. */
	firstRow: number;
	lastRow: number;
	/** The row the pointer is over, which gets its lane's branch named. */
	hoveredRow: number | null;
	/** Steps the drawing back so the rows a search matched read first. */
	dimmed: boolean;
	pointer: RefPointer;
}

const {
	rows,
	laneCount,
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

/**
 * Every open repository keeps its graph mounted, hidden by visibility rather
 * than removed, so a definition named the same in two of them is one id twice in
 * one document, and the browser resolves a reference to whichever came first.
 * Counted rather than random, since the goldens compare the markup.
 */
const scope = `g${nextGraphInstanceId()}`;
const HOVER_LINGER_MS = 50;

const settings = $derived({ ...DEFAULT_GRAPH_SETTINGS, rowHeight });
const geometry = $derived(makePathContext(settings));
const graph = $derived(buildGraphData(rows, laneCount));
const paths = $derived(buildOverlayPaths(graph, settings));
const pills = $derived(
	buildRefPillData(
		graph.nodes,
		rows,
		columns.refWidth,
		measureTextWidth,
		settings,
	),
);
const visible = $derived(
	getVisibleOverlayElements(paths, graph.nodes, firstRow, lastRow, pills),
);

const band = $derived(
	graphBand({
		columnWidth: columns.graphWidth,
		lanesWidth: pans.lanesWidth,
		pannedX: pans.graphOffset,
	}),
);
const bandX = $derived(columns.graphStart + COLUMN_PADDING_X);

/** The hovered row's lane name, as a real ref pill so it renders through the
 *  pill path rather than a second lookalike. Built from a copy of the hovered
 *  commit carrying that ref, which is what a pill is: a ref on a row. */
const ghostPill = $derived.by(() => {
	if (hoveredRow === null) return undefined;

	const commit = rows[hoveredRow];
	const node = graph.nodes[hoveredRow];
	const laneRef = laneRefForRow(rows, hoveredRow);
	if (!laneRef || !commit || commit.refs.length > 0 || !node) return undefined;

	// The pills index the rows by the node's own, so they need the whole list
	// with the hovered row carrying the ref: a list of that row alone finds none.
	const [pill] = buildRefPillData(
		[node],
		rows.with(hoveredRow, { ...commit, refs: [laneRef] }),
		columns.refWidth,
		measureTextWidth,
		settings,
	);
	return pill ? { ...pill, rowIndex: hoveredRow, isGhost: true } : undefined;
});
const shownPills = $derived(
	ghostPill ? [...visible.pills, ghostPill] : visible.pills,
);

/** The pill whose refs, or whose whole name, are laid over it. */
let openPill = $state.raw<OverlayRefPill | null>(null);
const closing = createOwnedTimer();

function enterPill(pill: OverlayRefPill) {
	closing.cancel();
	if (pill.overflowCount > 0 || pill.truncatedLabel !== pill.label)
		openPill = pill;
}

/** Leaves time to reach what the pill opened. */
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
		<!-- With the column hidden a row drops that cell and its message slides into
         the band, so anything painted there would land on top of it. -->
		{#if columns.visible.graph}
			<GraphLanes
				paths={visible.paths}
				dots={visible.dots}
				{geometry}
				{band}
				x={bandX}
				{height}
				definitions={scope}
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
			class="absolute z-50 pointer-events-auto"
			style:left="{openPill.x}px"
			style:top="{openPill.y - PILL_HEIGHT / 2}px"
		>
			{#if openPill.overflowCount > 0}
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
	opacity: var(--opacity-search-dim);
}
</style>
