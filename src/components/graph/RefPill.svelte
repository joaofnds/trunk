<svelte:options namespace="svg" />

<script lang="ts">
import {
	BADGE_HEIGHT,
	DOT_RADIUS,
	ICON_GAP,
	ICON_WIDTH,
	PILL_GAP,
	PILL_HEIGHT,
	PILL_PADDING_X,
	PILL_STROKE,
} from "../../lib/graph/graph-constants.js";
import {
	type OverlayRefPill,
	overflowBadgeWidth,
} from "../../lib/graph/ref-pill-data.js";
import { laneColor } from "../../lib/lane-color.js";
import { REF_ICONS } from "../../lib/refs/ref-icons.js";
import type { RefPointer } from "../../lib/refs/ref-menu.js";
import { checksOut, refOfLabel } from "../../lib/refs/shown-ref.js";
import HitArea from "../../lib/ui/HitArea.svelte";

interface Props {
	pill: OverlayRefPill;
	dotX: number | undefined;
	clip: string;
	pointer: RefPointer;
	onenter: () => void;
	onleave: () => void;
}

const { pill, dotX, clip, pointer, onenter, onleave }: Props = $props();

const FILL_OPACITY = 0.14;

const ref = $derived(refOfLabel(pill.primary));
const color = $derived(laneColor(pill.primary.color_index));
// A ghost pill's text fades through its color, not an opacity: WebKit paints
// HTML that has a layer of its own inside a foreignObject without the page zoom,
// off its pill (src/markup-classes.test.ts guards it).
const textColor = $derived(
	pill.isGhost ? `color-mix(in oklch, ${color} 50%, transparent)` : color,
);
const top = $derived(pill.centerY - PILL_HEIGHT / 2);
const right = $derived(pill.x + pill.width);
const strength = $derived(strengthOf(pill));
const PillIcon = $derived(REF_ICONS[ref.refType]);

const badgeX = $derived(right + PILL_GAP);
const badgeTop = $derived(pill.centerY - BADGE_HEIGHT / 2);
const badgeWidth = $derived(overflowBadgeWidth(pill.overflowCount));

function strengthOf({ isGhost, isRemoteOnly }: OverlayRefPill) {
	if (isGhost) return { line: 0.45, fill: 0.06, outline: 0.25, icon: 0.45 };

	const whole = { outline: 0.5, icon: 0.9 };
	if (isRemoteOnly) return { line: 0.67, fill: 0.1, ...whole };

	return { line: 1, fill: FILL_OPACITY, ...whole };
}
</script>

{#snippet connector(from: number, to: number, toY: number)}
	<line
		x1={from}
		y1={pill.centerY}
		x2={to}
		y2={toY}
		stroke={laneColor(pill.commitColorIndex)}
		stroke-width={ref.isHead ? PILL_STROKE * 2 : PILL_STROKE}
		opacity={strength.line}
		class:non-head={!ref.isHead && !pill.isRemoteOnly}
	/>
{/snippet}

{#if dotX !== undefined}
	{@render connector(
		pill.overflowCount > 0 ? badgeX + badgeWidth : right,
		dotX - (pill.isHollow ? DOT_RADIUS : 0),
		pill.dotCy,
	)}
	{#if pill.overflowCount > 0}
		{@render connector(right, badgeX, pill.centerY)}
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
		stroke-opacity={strength.outline}
	/>

	<g
		transform="translate({pill.x + PILL_PADDING_X}, {pill.centerY -
			ICON_WIDTH / 2})"
		opacity={strength.icon}
	>
		<PillIcon size={ICON_WIDTH} />
	</g>

	<foreignObject
		x={pill.x + PILL_PADDING_X + ICON_WIDTH + ICON_GAP}
		y={top}
		width={Math.ceil(pill.textWidth)}
		height={PILL_HEIGHT}
	>
		<span
			class={[
				"block font-sans text-small whitespace-nowrap overflow-hidden",
				ref.isHead ? "font-semibold" : "font-medium",
			]}
			style:line-height="{PILL_HEIGHT}px"
			style:color={textColor}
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
			fill-opacity={FILL_OPACITY}
			stroke={color}
			stroke-opacity={strength.outline}
		/>
		<foreignObject
			x={badgeX}
			y={badgeTop}
			width={badgeWidth}
			height={BADGE_HEIGHT}
		>
			<span
				class="block text-center whitespace-nowrap font-sans text-caption font-medium"
				style:color={textColor}
				style:line-height="{BADGE_HEIGHT}px"
				>+{pill.overflowCount}</span
			>
		</foreignObject>
	{/if}

	{#if !pill.isGhost}
		<foreignObject x={pill.x} y={top} width={pill.width} height={PILL_HEIGHT}>
			<HitArea
				aria-label={ref.shown}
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
					aria-label="{ref.shown} and {pill.overflowCount} more"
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
.non-head {
	filter: brightness(0.75);
}
</style>
