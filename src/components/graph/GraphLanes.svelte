<svelte:options namespace="svg" />

<script lang="ts">
import type { OverlayNode } from "../../lib/graph/active-lanes.js";
import {
	fadesRails,
	type GraphBand,
	heldDotX,
	railFade,
	showsRails,
} from "../../lib/graph/graph-band.js";
import {
	DASH,
	DOT_RADIUS,
	EDGE_STROKE,
} from "../../lib/graph/graph-constants.js";
import { LANE_COUNT, laneColor } from "../../lib/graph/lanes.js";
import type {
	OverlayPath,
	PathContext,
} from "../../lib/graph/overlay-paths.js";
import GraphDot from "./GraphDot.svelte";

interface Props {
	paths: readonly OverlayPath[];
	dots: readonly OverlayNode[];
	geometry: PathContext;
	band: GraphBand;
	/** Where the band starts in the drawing. */
	x: number;
	height: number;
	/** Ends the id of everything defined here, unique to this graph in the page. */
	definitions: string;
}

const { paths, dots, geometry, band, x, height, definitions }: Props = $props();

const fade = $derived(railFade(band));
const railColor = (colorIndex: number) =>
	fadesRails(band)
		? `url(#rail-fade-${colorIndex % LANE_COUNT}-${definitions})`
		: laneColor(colorIndex);
</script>

<defs>
	<clipPath id="graph-clip-{definitions}">
		<rect {x} y="0" width={band.width} {height} />
	</clipPath>
	<!-- A dot held at an edge is where its line ends, but the rail behind it keeps
       drawing and shows past the dot on the far side. Each lane color gets a
       gradient that fades it out across the hug, so the rail dies under the
       dots rather than stopping at a hard line short of them.

       Painted on each rail's own stroke. A mask over the layer would be
       rasterized at the full scroll height, which is the whole history rather
       than the rows on screen. -->
	{#if fadesRails(band)}
		{#each { length: LANE_COUNT } as _, lane}
			<!-- Authored in the rails group's own space: userSpaceOnUse resolves
           against the element that references the gradient, and that group
           carries the column offset and the pan. -->
			<linearGradient
				id="rail-fade-{lane}-{definitions}"
				gradientUnits="userSpaceOnUse"
				x1={band.pannedX}
				x2={band.pannedX + band.width}
			>
				{#each fade as { offset, opacity }}
					<stop
						{offset}
						stop-color="var(--lane-{lane})"
						stop-opacity={opacity}
					/>
				{/each}
			</linearGradient>
		{/each}
	{/if}
	<!-- The dots' own band. A dot is held to a lane centre, so half of it sits
       outside the rails' band at either edge, where that clip would slice it. It
       is the rails' band grown by a radius, which still ends inside the column's
       padding. -->
	<clipPath id="graph-dot-clip-{definitions}">
		<rect
			x={x - DOT_RADIUS}
			y="0"
			width={band.width + 2 * DOT_RADIUS}
			{height}
		/>
	</clipPath>
</defs>
<g clip-path="url(#graph-clip-{definitions})">
	<g class="overlay-paths" transform="translate({x - band.pannedX}, 0)">
		{#each showsRails(band) ? paths : [] as path}
			<path
				d={path.d}
				fill="none"
				stroke={railColor(path.colorIndex)}
				stroke-width={EDGE_STROKE}
				stroke-linecap="round"
				stroke-dasharray={path.dashed ? `${DASH} ${DASH}` : "none"}
			/>
		{/each}
	</g>
</g>
<g clip-path="url(#graph-dot-clip-{definitions})">
	<g class="overlay-dots" transform="translate({x}, 0)">
		{#each dots as node}
			<GraphDot
				{node}
				cx={heldDotX(geometry.cx(node.x), band)}
				cy={geometry.cy(node.y)}
			/>
		{/each}
	</g>
</g>
