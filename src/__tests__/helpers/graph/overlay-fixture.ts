import { ROW_HEIGHT } from "../../../lib/chrome-heights.js";
import type {
	OverlayConnection,
	OverlayGraphData,
	OverlayNode,
} from "../../../lib/graph/active-lanes.js";
import { LANE_WIDTH } from "../../../lib/graph/graph-constants.js";
import type { OverlayPath } from "../../../lib/graph/overlay-paths.js";
import type { OverlayRefPill } from "../../../lib/graph/ref-pill-data.js";
import { makeRef } from "../factories.js";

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

export function makeConnection(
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

export function makePath(overrides: {
	minRow: number;
	maxRow: number;
	colorIndex?: number;
	dashed?: boolean;
}): OverlayPath {
	return {
		svgPath: "M 0 0 V 100",
		colorIndex: overrides.colorIndex ?? 0,
		dashed: overrides.dashed ?? false,
		minRow: overrides.minRow,
		maxRow: overrides.maxRow,
	};
}

export function makePill(rowIndex: number): OverlayRefPill {
	const ref = makeRef({ short_name: "main" });

	return {
		x: 4,
		centerY: rowIndex * 36 + 18,
		width: 60,
		textWidth: 52,
		primary: ref,
		truncatedLabel: "main",
		isRemoteOnly: false,
		overflowCount: 0,
		allRefs: [ref],
		dotCx: 8,
		dotCy: rowIndex * 36 + 18,
		commitColorIndex: 0,
		rowIndex,
		isHollow: false,
	};
}
