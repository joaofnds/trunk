import { COLUMN_PADDING_X, DOT_RADIUS, LANE_WIDTH } from "./graph-constants.js";

/** The strip of the Graph column its lanes are drawn in, and the part of each
 *  edge where dots gather once lanes run past it. */
export interface GraphBand {
	readonly width: number;
	/** How much of the lanes is panned out past the band's start. */
	readonly pannedX: number;
	readonly hugLeft: number;
	readonly hugRight: number;
}

interface PannedLanes {
	readonly columnWidth: number;
	readonly lanesWidth: number;
	readonly pannedX: number;
}

/** What a pile of dots held at an edge covers at most: one dot and its padding. */
const HUG_MAX = 2 * DOT_RADIUS + COLUMN_PADDING_X;

/** Where the fade reaches zero, measured in from the band's edge. A dot held
 *  there sits half a lane in, and the rail carries on half a radius past its
 *  centre: enough to read as the line ending under the dot, not so much that it
 *  stops short of it and leaves a gap. */
const FADE_END_INSET = LANE_WIDTH / 2 - DOT_RADIUS / 2;

/**
 * Each hug is as wide as the lanes overrun its edge, so it arrives as the first
 * dot starts being pulled in and grows no wider than the dots cover. It is
 * measured from the column and the lane count, never from the dots on screen,
 * or it would appear and vanish as the list scrolls.
 */
export function graphBand(lanes: PannedLanes): GraphBand {
	const { columnWidth, lanesWidth, pannedX } = lanes;
	const width = columnWidth - 2 * COLUMN_PADDING_X;

	return {
		width,
		pannedX,
		hugLeft: held(pannedX),
		hugRight: held(lanesWidth - pannedX - width),
	};
}

function held(overrun: number): number {
	return Math.min(HUG_MAX, Math.max(0, overrun));
}

export function fadesRails({ hugLeft, hugRight }: GraphBand): boolean {
	return hugLeft > 0 || hugRight > 0;
}

/** Whether any rail shows. Once the hugs take the whole band there is no stretch
 *  left to fade from, and a gradient across it would leave the rail opaque at
 *  one edge, a faint line through a fully collapsed column. */
export function showsRails({ width, hugLeft, hugRight }: GraphBand): boolean {
	return width - hugLeft - hugRight > 0;
}

interface FadeStop {
	/** How far across the band it stands, from 0 to 1. */
	readonly offset: number;
	readonly opacity: 0 | 1;
}

/** The stops that end a rail under the dots held at each edge it runs past. */
export function railFade({
	width,
	hugLeft,
	hugRight,
}: GraphBand): readonly FadeStop[] {
	const left: readonly FadeStop[] = [
		{ offset: 0, opacity: 0 },
		{ offset: FADE_END_INSET / width, opacity: 0 },
		{ offset: hugLeft / width, opacity: 1 },
	];
	const right: readonly FadeStop[] = [
		{ offset: (width - hugRight) / width, opacity: 1 },
		{ offset: (width - FADE_END_INSET) / width, opacity: 0 },
		{ offset: 1, opacity: 0 },
	];

	return [...(hugLeft > 0 ? left : []), ...(hugRight > 0 ? right : [])];
}

/** Where a dot is drawn: at `laneX`, its lane's centre before any pan, or slid
 *  along its row to stay inside the band. */
export function heldDotX(laneX: number, band: GraphBand): number {
	const halfLane = LANE_WIDTH / 2;

	return Math.max(
		halfLane,
		Math.min(band.width - halfLane, laneX - band.pannedX),
	);
}
