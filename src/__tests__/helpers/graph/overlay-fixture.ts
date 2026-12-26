import { ROW_HEIGHT } from "../../../lib/chrome-heights.js";
import type {
	OverlayConnection,
	OverlayGraphData,
	OverlayNode,
} from "../../../lib/graph/active-lanes.js";
import { LANE_WIDTH } from "../../../lib/graph/graph-constants.js";

export function cx(column: number): number {
	return column * LANE_WIDTH + LANE_WIDTH / 2;
}

export function cy(row: number): number {
	return row * ROW_HEIGHT + ROW_HEIGHT / 2;
}

export function makeNode(at: Partial<OverlayNode>): OverlayNode {
	return {
		x: 0,
		y: 0,
		colorIndex: 0,
		mark: "commit",
		isBranchTip: false,
		...at,
	};
}

type ConnectionEnds = Pick<
	OverlayConnection,
	"childX" | "childY" | "parentX" | "parentY"
>;

export function makeConn(
	between: ConnectionEnds & Partial<OverlayConnection>,
): OverlayConnection {
	return { colorIndex: 0, dashed: false, ...between };
}

export function makeGraphData(
	connections: readonly OverlayConnection[],
	nodes: readonly OverlayNode[] = [],
): OverlayGraphData {
	return { nodes, connections };
}
