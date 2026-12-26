import type { GraphCommit } from "../command-replies.js";
import { itemAt } from "../item-at.js";
import { type GraphRow, indexOfCommit, WipRow } from "./wip-row.js";

type NodeMark = "commit" | "merge" | "stash" | "wip";

/** A row's dot, its place counted in lanes across and rows down. */
export interface OverlayNode {
	readonly x: number;
	readonly y: number;
	readonly colorIndex: number;
	readonly mark: NodeMark;
	readonly isBranchTip: boolean;
}

export interface OverlayConnection {
	readonly childX: number;
	readonly childY: number;
	readonly parentX: number;
	readonly parentY: number;
	readonly colorIndex: number;
	readonly dashed: boolean;
}

export interface OverlayGraphData {
	readonly nodes: readonly OverlayNode[];
	readonly connections: readonly OverlayConnection[];
}

interface LoadedPage {
	readonly nodeByOid: ReadonlyMap<string, OverlayNode>;
	readonly lastRow: number;
}

export function buildGraphData(rows: readonly GraphRow[]): OverlayGraphData {
	const nodes = rows.map(nodeOf);
	const page: LoadedPage = {
		nodeByOid: nodesByOid(rows, nodes),
		lastRow: rows.length - 1,
	};

	const connections = rows.flatMap((row, y) =>
		row instanceof WipRow
			? wipConnections(row, y, rows)
			: parentConnections(row, y, page),
	);

	return { nodes, connections };
}

function nodeOf(row: GraphRow, y: number): OverlayNode {
	if (row instanceof WipRow) {
		const { column, colorIndex } = row;
		return { x: column, y, colorIndex, mark: "wip", isBranchTip: false };
	}

	return {
		x: row.column,
		y,
		colorIndex: row.color_index,
		mark: markOf(row),
		isBranchTip: row.is_branch_tip,
	};
}

function markOf(commit: GraphCommit): NodeMark {
	if (commit.is_stash) return "stash";

	return commit.is_merge ? "merge" : "commit";
}

function nodesByOid(
	rows: readonly GraphRow[],
	nodes: readonly OverlayNode[],
): ReadonlyMap<string, OverlayNode> {
	const byOid = new Map<string, OverlayNode>();
	for (const [y, row] of rows.entries()) {
		if (!(row instanceof WipRow)) byOid.set(row.oid, itemAt(nodes, y));
	}

	return byOid;
}

/**
 * The dashed line from the WIP row down to the topmost head-chain row, which
 * exists even while HEAD is detached mid-rebase, unlike `is_head`. No line
 * where that row is not loaded.
 *
 * The line breaks at every row in its column, so the dashes never cross a
 * commit's dot. A stash still inline and the unpulled commits of a branch
 * behind its upstream both sit there for a moment: when a clean worktree turns
 * dirty, the counts that add the WIP row land before the refreshed graph that
 * moves those rows aside.
 */
function wipConnections(
	{ column, colorIndex }: WipRow,
	wipY: number,
	rows: readonly GraphRow[],
): OverlayConnection[] {
	const headY = indexOfCommit(rows, (commit) => commit.in_head_chain);
	if (headY === -1) return [];

	const stops: number[] = [];
	for (let y = wipY + 1; y < headY; y++) {
		if (itemAt(rows, y).column === column) stops.push(y);
	}
	stops.push(headY);

	return stops.map((stop, i) => ({
		childX: column,
		childY: stops[i - 1] ?? wipY,
		parentX: column,
		parentY: stop,
		colorIndex,
		dashed: true,
	}));
}

function parentConnections(
	commit: GraphCommit,
	row: number,
	{ nodeByOid, lastRow }: LoadedPage,
): OverlayConnection[] {
	const connections: OverlayConnection[] = [];
	for (const parentOid of commit.parent_oids) {
		const parent = nodeByOid.get(parentOid);
		const end = parent
			? {
					parentX: parent.x,
					parentY: parent.y,
					colorIndex: connectionColor(commit, parent),
				}
			: offPageEnd(commit, lastRow);
		if (!end) continue;

		connections.push({
			childX: commit.column,
			childY: row,
			dashed: commit.is_stash,
			...end,
		});
	}

	return connections;
}

/**
 * Where the lane of a commit ends when its parent sits beyond the loaded page.
 * Placement holds the commit's column down to that parent, which its straight
 * edge says, so the lane runs to the last loaded row. Without it the commit
 * would be a dot with nothing leaving it, as if history started there.
 */
function offPageEnd(
	commit: GraphCommit,
	lastRow: number,
): Pick<OverlayConnection, "parentX" | "parentY" | "colorIndex"> | undefined {
	const lane = straightEdge(commit);
	return (
		lane && {
			parentX: commit.column,
			parentY: lastRow,
			colorIndex: lane.color_index,
		}
	);
}

function connectionColor(commit: GraphCommit, parent: OverlayNode): number {
	if (parent.x === commit.column) {
		return straightEdge(commit)?.color_index ?? commit.color_index;
	}

	return commit.is_merge ? parent.colorIndex : commit.color_index;
}

function straightEdge(
	commit: GraphCommit,
): GraphCommit["edges"][number] | undefined {
	return commit.edges.find(
		({ from_column, to_column }) =>
			from_column === commit.column && to_column === commit.column,
	);
}
