<svelte:options namespace="svg" />

<script lang="ts">
import type { OverlayNode } from "../../lib/graph/active-lanes.js";
import {
	DASH,
	DOT_RADIUS,
	EDGE_STROKE,
	MERGE_STROKE,
} from "../../lib/graph/graph-constants.js";
import { wipMarkerPath } from "../../lib/graph/overlay-paths.js";
import { laneColor } from "../../lib/lane-color.js";

interface Props {
	node: OverlayNode;
	cx: number;
	cy: number;
}

const { node, cx, cy }: Props = $props();

const color = $derived(laneColor(node.colorIndex));

const OUTLINED_RADIUS = DOT_RADIUS - EDGE_STROKE / 2;
</script>

{#if node.mark === "wip"}
	<path
		d={wipMarkerPath(cx, cy, OUTLINED_RADIUS)}
		fill="none"
		stroke={color}
		stroke-width={EDGE_STROKE}
	/>
{:else if node.mark === "stash"}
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
{:else if node.mark === "merge"}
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
