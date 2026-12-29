import type {
	OverlayConnection,
	OverlayGraphData,
	OverlayNode,
} from "./active-lanes.js";
import { DASH, DOT_RADIUS, LANE_WIDTH } from "./graph-constants.js";

export interface OverlayPath {
	readonly svgPath: string;
	readonly colorIndex: number;
	readonly dashed: boolean;
	readonly minRow: number;
	readonly maxRow: number;
}

export interface PathContext {
	readonly cx: (col: number) => number;
	readonly cy: (row: number) => number;
}

export function makePathContext(rowHeight: number): PathContext {
	return {
		cx: (col) => col * LANE_WIDTH + LANE_WIDTH / 2,
		cy: (row) => row * rowHeight + rowHeight / 2,
	};
}

const CORNER_RADIUS = LANE_WIDTH / 2;

/**
 * Control point offset, as a share of the radius, that makes a cubic bezier a
 * quarter circle: 4(√2−1)/3.
 */
const KAPPA = (4 * (Math.SQRT2 - 1)) / 3;

const MARKER_GAP = DOT_RADIUS + DASH;

export function buildOverlayPaths(
	data: OverlayGraphData,
	rowHeight: number,
): OverlayPath[] {
	const context = makePathContext(rowHeight);
	const nodeByRow = new Map(data.nodes.map((node) => [node.y, node]));

	return data.connections.map((connection) => ({
		svgPath: pathOf(connection, nodeByRow, context),
		colorIndex: connection.colorIndex,
		dashed: connection.dashed,
		minRow: Math.min(connection.childY, connection.parentY),
		maxRow: Math.max(connection.childY, connection.parentY),
	}));
}

interface Route {
	readonly childX: number;
	readonly childY: number;
	readonly parentX: number;
	readonly parentY: number;
	readonly columnSign: number;
	readonly rowSign: number;
	readonly childGap: number;
	readonly parentGap: number;
}

function pathOf(
	connection: OverlayConnection,
	nodeByRow: ReadonlyMap<number, OverlayNode>,
	{ cx, cy }: PathContext,
): string {
	const child = nodeAt(nodeByRow, {
		column: connection.childX,
		row: connection.childY,
	});
	const parent = nodeAt(nodeByRow, {
		column: connection.parentX,
		row: connection.parentY,
	});
	const route: Route = {
		childX: cx(connection.childX),
		childY: cy(connection.childY),
		parentX: cx(connection.parentX),
		parentY: cy(connection.parentY),
		columnSign: Math.sign(connection.parentX - connection.childX),
		rowSign: Math.sign(connection.parentY - connection.childY),
		childGap: stopsShortOfMarker(child) ? MARKER_GAP : 0,
		parentGap: stopsShortOfMarker(parent) ? MARKER_GAP : 0,
	};

	if (connection.childX === connection.parentX) return straightPath(route);

	return child?.mark === "merge" ? mergePath(route) : forkPath(route);
}

/** Undefined where the connection runs off the loaded page through a row
 *  whose own node sits in another column. */
function nodeAt(
	nodeByRow: ReadonlyMap<number, OverlayNode>,
	{ column, row }: { readonly column: number; readonly row: number },
): OverlayNode | undefined {
	const node = nodeByRow.get(row);
	return node?.x === column ? node : undefined;
}

/** A stash square and the WIP ring are unfilled, so a rail run to their centre shows through them. */
function stopsShortOfMarker(node: OverlayNode | undefined): boolean {
	if (!node) return false;

	const { mark, isBranchTip } = node;

	return (
		mark === "stash" || mark === "wip" || (mark === "merge" && isBranchTip)
	);
}

function straightPath(route: Route): string {
	const { childX, childY, parentY, rowSign, childGap, parentGap } = route;
	return `M ${childX} ${childY + rowSign * childGap} V ${parentY - rowSign * parentGap}`;
}

function mergePath(route: Route): string {
	const { childX, childY, parentX, parentY, columnSign, rowSign, parentGap } =
		route;
	return [
		`M ${childX} ${childY}`,
		`H ${parentX - columnSign * CORNER_RADIUS}`,
		`C ${parentX - columnSign * (1 - KAPPA) * CORNER_RADIUS} ${childY}`,
		`${parentX} ${childY + rowSign * KAPPA * CORNER_RADIUS}`,
		`${parentX} ${childY + rowSign * CORNER_RADIUS}`,
		`V ${parentY - rowSign * parentGap}`,
	].join(" ");
}

function forkPath(route: Route): string {
	const { childX, childY, parentX, parentY, columnSign, rowSign } = route;
	return [
		`M ${childX} ${childY + rowSign * route.childGap}`,
		`V ${parentY - rowSign * CORNER_RADIUS}`,
		`C ${childX} ${parentY - rowSign * (1 - KAPPA) * CORNER_RADIUS}`,
		`${childX + columnSign * KAPPA * CORNER_RADIUS} ${parentY}`,
		`${childX + columnSign * CORNER_RADIUS} ${parentY}`,
		`H ${parentX - columnSign * route.parentGap}`,
	].join(" ");
}

/** One arc per dash, since a dashed circle would leave the dashes to the
 *  platform's own measure of the curve, which differs between platforms by
 *  enough to move them a pixel. The dash is stretched or shrunk so a whole
 *  number goes round, or the last would touch the first. */
export function wipMarkerPath(cx: number, cy: number, radius: number): string {
	const circumference = 2 * Math.PI * radius;
	const dashCount = Math.round(circumference / (2 * DASH));
	const dash = circumference / (2 * dashCount);

	const ring = { cx, cy, radius };
	const arcs: string[] = [];
	for (let i = 0; i < dashCount; i++) {
		arcs.push(ringArc(ring, { from: 2 * i * dash, length: dash }));
	}

	return arcs.join(" ");
}

interface Ring {
	readonly cx: number;
	readonly cy: number;
	readonly radius: number;
}

function ringArc(
	ring: Ring,
	{ from, length }: { readonly from: number; readonly length: number },
): string {
	return `M ${ringPoint(ring, from)} A ${ring.radius} ${ring.radius} 0 0 1 ${ringPoint(ring, from + length)}`;
}

/** To a thousandth of a pixel, since the render goldens hold these
 *  coordinates and the last digits of `Math.cos` and `Math.sin` differ
 *  between JavaScript runtimes. */
function ringPoint({ cx, cy, radius }: Ring, along: number): string {
	const x = cx + radius * Math.cos(along / radius);
	const y = cy + radius * Math.sin(along / radius);

	return `${Math.round(x * 1000) / 1000} ${Math.round(y * 1000) / 1000}`;
}
