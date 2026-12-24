<svelte:options namespace="svg" />

<script lang="ts">
import {
	BADGE_FONT_SIZE,
	BADGE_HEIGHT,
	DOT_RADIUS,
	ICON_GAP,
	ICON_WIDTH,
	PILL_FONT_SIZE,
	PILL_GAP,
	PILL_HEIGHT,
	PILL_PADDING_X,
	PILL_STROKE,
} from "../../lib/graph/graph-constants.js";
import { laneColor } from "../../lib/graph/lanes.js";
import { overflowBadgeWidth } from "../../lib/graph/ref-pill-data.js";
import { REF_ICONS } from "../../lib/refs/ref-icons.js";
import type { RefPointer } from "../../lib/refs/ref-menu.js";
import { checksOut, refOfPill } from "../../lib/refs/shown-ref.js";
import type { OverlayRefPill } from "../../lib/types.js";
import HitArea from "../../lib/ui/HitArea.svelte";

interface Props {
	pill: OverlayRefPill;
	/** Where the commit's dot is drawn, or undefined while the Graph column is
	 *  hidden and no line reaches it. */
	dotX: number | undefined;
	/** The clip that keeps the pill inside the Branch/Tag column. */
	clip: string;
	pointer: RefPointer;
	onenter: () => void;
	onleave: () => void;
}

const { pill, dotX, clip, pointer, onenter, onleave }: Props = $props();

const color = $derived(laneColor(pill.colorIndex));
// A ghost pill's text fades through its color, not an opacity: WebKit paints
// HTML that has a layer of its own inside a foreignObject without the page zoom,
// off its pill (src/markup-classes.test.ts guards it).
const textColor = $derived(
	pill.isGhost ? `color-mix(in oklch, ${color} 50%, transparent)` : color,
);
const top = $derived(pill.y - PILL_HEIGHT / 2);
const right = $derived(pill.x + pill.width);
const outline = $derived(pill.isGhost ? 0.25 : 0.5);
const strength = $derived(strengthOf(pill));
const PillIcon = $derived(REF_ICONS[pill.refType]);

const badgeX = $derived(right + PILL_GAP);
const badgeTop = $derived(pill.y - BADGE_HEIGHT / 2);
const badgeWidth = $derived(overflowBadgeWidth(pill.overflowCount));

const ref = $derived(refOfPill(pill));

/** How strongly the pill's lines and its fill draw. */
function strengthOf({ isGhost, isRemoteOnly }: OverlayRefPill) {
	if (isGhost) return { line: 0.45, fill: 0.06 };
	if (isRemoteOnly) return { line: 0.67, fill: 0.1 };

	return { line: 1, fill: 0.14 };
}
</script>

<!-- What joins the pill to its badge and to its dot. The badge sits between the
     two lines with none behind it, so it reads as solid yet stays connected. -->
{#snippet connector(from: number, to: number, toY: number)}
	<line
		x1={from}
		y1={pill.y}
		x2={to}
		y2={toY}
		stroke={laneColor(pill.commitColorIndex)}
		stroke-width={pill.isHead ? PILL_STROKE * 2 : PILL_STROKE}
		opacity={strength.line}
		class:non-head={!pill.isHead && !pill.isRemoteOnly}
	/>
{/snippet}

{#if dotX !== undefined}
	{@render connector(
		pill.overflowCount > 0 ? badgeX + badgeWidth : right,
		dotX - (pill.isHollow ? DOT_RADIUS : 0),
		pill.dotCy,
	)}
	{#if pill.overflowCount > 0}
		{@render connector(right, badgeX, pill.y)}
	{/if}
{/if}

<g clip-path={clip}>
	<rect
		x={pill.x}
		y={top}
		width={pill.width}
		height={PILL_HEIGHT}
		rx={PILL_HEIGHT / 2}
		ry={PILL_HEIGHT / 2}
		fill={color}
		fill-opacity={strength.fill}
		stroke={color}
		stroke-opacity={outline}
	/>

	<g
		transform="translate({pill.x + PILL_PADDING_X}, {pill.y - ICON_WIDTH / 2})"
		opacity={pill.isGhost ? 0.45 : 0.9}
	>
		<PillIcon size={ICON_WIDTH} />
	</g>

	<!-- As wide as the text was measured, with the icon placed on its own, so no
       layout inside it decides the text's width. -->
	<foreignObject
		x={pill.x + PILL_PADDING_X + ICON_WIDTH + ICON_GAP}
		y={top}
		width={Math.ceil(pill.textWidth)}
		height={PILL_HEIGHT}
	>
		<span
			class="block font-sans whitespace-nowrap overflow-hidden"
			style:line-height="{PILL_HEIGHT}px"
			style:color={textColor}
			style:font-size="{PILL_FONT_SIZE}px"
			style:font-weight={pill.isHead ? 700 : 500}
			>{pill.truncatedLabel}</span
		>
	</foreignObject>

	{#if pill.overflowCount > 0}
		<rect
			x={badgeX}
			y={badgeTop}
			width={badgeWidth}
			height={BADGE_HEIGHT}
			rx={BADGE_HEIGHT / 2}
			ry={BADGE_HEIGHT / 2}
			fill={color}
			fill-opacity="0.14"
			stroke={color}
			stroke-opacity={outline}
		/>
		<foreignObject
			x={badgeX}
			y={badgeTop}
			width={badgeWidth}
			height={BADGE_HEIGHT}
		>
			<span
				class="block text-center whitespace-nowrap font-sans font-medium"
				style:color={textColor}
				style:font-size="{BADGE_FONT_SIZE}px"
				style:line-height="{BADGE_HEIGHT}px"
				>+{pill.overflowCount}</span
			>
		</foreignObject>
	{/if}

	<!-- The pointer's targets, over everything the pill draws. A ghost pill has
       none, since it names a lane and not a ref on its row. -->
	{#if !pill.isGhost}
		<foreignObject x={pill.x} y={top} width={pill.width} height={PILL_HEIGHT}>
			<HitArea
				aria-label={pill.label}
				shape="pill"
				cursor={checksOut(ref) ? "pointer" : "context-menu"}
				onfocus={pointer.onfocus}
				onmouseenter={onenter}
				onmouseleave={onleave}
				oncontextmenu={(event) => pointer.openMenu(event, ref)}
				ondblclick={checksOut(ref)
					? (event: MouseEvent) => pointer.checkOut(event, ref)
					: undefined}
			/>
		</foreignObject>
		{#if pill.overflowCount > 0}
			<foreignObject
				x={badgeX}
				y={badgeTop}
				width={badgeWidth}
				height={BADGE_HEIGHT}
			>
				<HitArea
					aria-label="{pill.label} and {pill.overflowCount} more"
					shape="pill"
					onfocus={pointer.onfocus}
					onmouseenter={onenter}
					onmouseleave={onleave}
				/>
			</foreignObject>
		{/if}
	{/if}
</g>

<style>
/* A connector to a branch that is not HEAD is drawn a shade darker than its
   lane, so the checked-out branch's connector is the one that stands out. */
.non-head {
	filter: brightness(0.75);
}
</style>
