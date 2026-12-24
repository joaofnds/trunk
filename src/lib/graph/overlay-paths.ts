import type {
	GraphDisplaySettings,
	OverlayConnection,
	OverlayGraphData,
	OverlayNode,
	OverlayPath,
} from "../types.js";
import { DASH, DEFAULT_GRAPH_SETTINGS } from "./graph-constants.js";

/** Pre-computed coordinate helpers derived from display settings. */
export interface PathContext {
	cx: (col: number) => number;
	cy: (row: number) => number;
	/** Fixed corner radius for cubic bezier connections (= laneWidth / 2) */
	R: number;
	dotRadius: number;
}

export function makePathContext(s: GraphDisplaySettings): PathContext {
	const { rowHeight, laneWidth, dotRadius } = s;
	return {
		cx: (col) => col * laneWidth + laneWidth / 2,
		cy: (row) => row * rowHeight + rowHeight / 2,
		R: laneWidth / 2,
		dotRadius,
	};
}

/**
 * Control point offset, as a share of the radius, that makes a cubic bezier a
 * quarter circle: 4(√2−1)/3.
 */
const KAPPA = (4 * (Math.SQRT2 - 1)) / 3;

/** Gap between path end and marker edge, one gap of the dashed strokes */
const DASH_GAP = DASH;

export function buildOverlayPaths(
	data: OverlayGraphData,
	settings: GraphDisplaySettings = DEFAULT_GRAPH_SETTINGS,
): OverlayPath[] {
	const ctx = makePathContext(settings);
	const nodeByRow = new Map(data.nodes.map((node) => [node.y, node]));

	return data.connections.map((conn) => ({
		d: pathOf(conn, nodeByRow, ctx),
		colorIndex: conn.colorIndex,
		dashed: conn.dashed,
		minRow: Math.min(conn.childY, conn.parentY),
		maxRow: Math.max(conn.childY, conn.parentY),
	}));
}

/** A connection's two ends in pixels, and how to turn between them. */
interface Route {
	readonly childX: number;
	readonly childY: number;
	readonly parentX: number;
	readonly parentY: number;
	/** Which way the parent lies from the child: 1 for right and down. */
	readonly columnSign: number;
	readonly rowSign: number;
	/** How far short of each centre the path stops. */
	readonly childGap: number;
	readonly parentGap: number;
	/** The radius of the turn. */
	readonly R: number;
}

function pathOf(
	conn: OverlayConnection,
	nodeByRow: ReadonlyMap<number, OverlayNode>,
	{ cx, cy, R, dotRadius }: PathContext,
): string {
	const child = nodeAt(nodeByRow, conn.childX, conn.childY);
	const parent = nodeAt(nodeByRow, conn.parentX, conn.parentY);
	const markerGap = dotRadius + DASH_GAP;
	const route: Route = {
		childX: cx(conn.childX),
		childY: cy(conn.childY),
		parentX: cx(conn.parentX),
		parentY: cy(conn.parentY),
		columnSign: Math.sign(conn.parentX - conn.childX),
		rowSign: Math.sign(conn.parentY - conn.childY),
		childGap: stopsShortOfMarker(child) ? markerGap : 0,
		parentGap: stopsShortOfMarker(parent) ? markerGap : 0,
		R,
	};

	if (conn.childX === conn.parentX) return straightPath(route);

	return child?.isMerge ? mergePath(route) : forkPath(route);
}

/** The node a connection ends on, or undefined where it runs off the loaded page
 *  through a row whose own node sits in another column. Each row holds one node. */
function nodeAt(
	nodeByRow: ReadonlyMap<number, OverlayNode>,
	column: number,
	row: number,
): OverlayNode | undefined {
	const node = nodeByRow.get(row);
	return node?.x === column ? node : undefined;
}

/** A stash square and the WIP ring are unfilled, so a rail run to their centre shows through them. */
function stopsShortOfMarker(node: OverlayNode | undefined): boolean {
	if (!node) return false;

	return node.isStash || node.isWip || (node.isBranchTip && node.isMerge);
}

function straightPath(route: Route): string {
	const { childX, childY, parentY, rowSign, childGap, parentGap } = route;
	return `M ${childX} ${childY + rowSign * childGap} V ${parentY - rowSign * parentGap}`;
}

/** Across to the parent's column, then along it to the parent. */
function mergePath(route: Route): string {
	const {
		childX,
		childY,
		parentX,
		parentY,
		columnSign,
		rowSign,
		parentGap,
		R,
	} = route;
	return [
		`M ${childX} ${childY}`,
		`H ${parentX - columnSign * R}`,
		`C ${parentX - columnSign * (1 - KAPPA) * R} ${childY}`,
		`${parentX} ${childY + rowSign * KAPPA * R}`,
		`${parentX} ${childY + rowSign * R}`,
		`V ${parentY - rowSign * parentGap}`,
	].join(" ");
}

/** Along the child's own column to the parent's row, then across to the parent. */
function forkPath(route: Route): string {
	const { childX, childY, parentX, parentY, columnSign, rowSign, R } = route;
	return [
		`M ${childX} ${childY + rowSign * route.childGap}`,
		`V ${parentY - rowSign * R}`,
		`C ${childX} ${parentY - rowSign * (1 - KAPPA) * R}`,
		`${childX + columnSign * KAPPA * R} ${parentY}`,
		`${childX + columnSign * R} ${parentY}`,
		`H ${parentX - columnSign * route.parentGap}`,
	].join(" ");
}

/**
 * The WIP marker's dashed ring as one arc per dash, from its rightmost point,
 * clockwise. A dashed circle would leave the dashes to the platform's own
 * measure of the curve, which differs between platforms by enough to move
 * them a pixel, as CI's runner did. The dash is stretched or shrunk from
 * `DASH` so a whole number of dashes and gaps goes round, since a ring that
 * ends partway through a period leaves its last dash touching the first.
 */
export function wipMarkerPath(cx: number, cy: number, r: number): string {
	const circumference = 2 * Math.PI * r;
	const dashCount = Math.round(circumference / (2 * DASH));
	const dash = circumference / (2 * dashCount);

	const ring = { cx, cy, r };
	const arcs: string[] = [];
	for (let i = 0; i < dashCount; i++) {
		arcs.push(ringArc(ring, 2 * i * dash, dash));
	}
	return arcs.join(" ");
}

interface Ring {
	readonly cx: number;
	readonly cy: number;
	readonly r: number;
}

/** A short clockwise arc of the ring, `length` long, from a distance along it
 *  from its rightmost point. */
function ringArc(ring: Ring, from: number, length: number): string {
	const { r } = ring;
	return `M ${ringPoint(ring, from)} A ${r} ${r} 0 0 1 ${ringPoint(ring, from + length)}`;
}

/**
 * The point a distance along the ring from its rightmost point, clockwise, to a
 * thousandth of a pixel. The render goldens hold these coordinates, and the last
 * digits of `Math.cos` and `Math.sin` differ between JavaScript runtimes.
 */
function ringPoint({ cx, cy, r }: Ring, along: number): string {
	const x = cx + r * Math.cos(along / r);
	const y = cy + r * Math.sin(along / r);
	return `${Math.round(x * 1000) / 1000} ${Math.round(y * 1000) / 1000}`;
}
