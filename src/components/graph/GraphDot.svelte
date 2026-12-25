<svelte:options namespace="svg" />

<script lang="ts">
import type { OverlayNode } from "../../lib/graph/active-lanes.js";
import {
	DASH,
	DOT_RADIUS,
	EDGE_STROKE,
	MERGE_STROKE,
} from "../../lib/graph/graph-constants.js";
import { laneColor } from "../../lib/graph/lanes.js";
import { wipMarkerPath } from "../../lib/graph/overlay-paths.js";

interface Props {
	node: OverlayNode;
	cx: number;
	cy: number;
}

const { node, cx, cy }: Props = $props();

const color = $derived(laneColor(node.colorIndex));

// A stroke straddles the path it is drawn on, so half of it falls outside. Every
// stroked marker is inset by half its stroke, which makes all four kinds as wide
// as the filled dot.
const OUTLINED_RADIUS = DOT_RADIUS - EDGE_STROKE / 2;
</script>

{#if node.isWip}
	<path
		d={wipMarkerPath(cx, cy, OUTLINED_RADIUS)}
		fill="none"
		stroke={color}
		stroke-width={EDGE_STROKE}
	/>
{:else if node.isStash}
	<rect
		x={cx - OUTLINED_RADIUS}
		y={cy - OUTLINED_RADIUS}
		width={2 * OUTLINED_RADIUS}
		height={2 * OUTLINED_RADIUS}
		fill="none"
		stroke={color}
		stroke-width={EDGE_STROKE}
		stroke-dasharray="{DASH} {DASH}"
	/>
{:else if node.isMerge}
	<circle
		{cx}
		{cy}
		r={DOT_RADIUS - MERGE_STROKE / 2}
		fill="var(--color-surface)"
		stroke={color}
		stroke-width={MERGE_STROKE}
	/>
{:else}
	<circle {cx} {cy} r={DOT_RADIUS} fill={color} />
{/if}
