import type { GraphCommit } from "../command-replies.js";
import { isWipRow } from "./wip-row.js";

/** A commit's dot, its place counted in lanes across and rows down. */
export interface OverlayNode {
	readonly oid: string;
	readonly x: number;
	readonly y: number;
	readonly colorIndex: number;
	readonly isMerge: boolean;
	readonly isBranchTip: boolean;
	readonly isStash: boolean;
	readonly isWip: boolean;
}

/** The line from a commit to one parent, its ends counted as a dot's place
 *  is. */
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

/** The commits loaded so far, which a parent may sit beyond. */
interface LoadedPage {
	readonly nodeByOid: ReadonlyMap<string, OverlayNode>;
	readonly lastRow: number;
}

export function buildGraphData(
	commits: readonly GraphCommit[],
): OverlayGraphData {
	const nodes = commits.map(nodeOf);
	const page: LoadedPage = {
		nodeByOid: new Map(nodes.map((node) => [node.oid, node])),
		lastRow: commits.length - 1,
	};

	const connections = commits.flatMap((commit, row) =>
		isWipRow(commit)
			? wipConnections(commits, row)
			: parentConnections(commit, row, page),
	);

	return { nodes, connections };
}

function nodeOf(commit: GraphCommit, row: number): OverlayNode {
	return {
		oid: commit.oid,
		x: commit.column,
		y: row,
		colorIndex: commit.color_index,
		isMerge: commit.is_merge,
		isBranchTip: commit.is_branch_tip,
		isStash: commit.is_stash,
		isWip: isWipRow(commit),
	};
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
	commits: readonly GraphCommit[],
	wipRow: number,
): OverlayConnection[] {
	const headRow = commits.findIndex(
		(commit, row) => row > wipRow && commit.in_head_chain,
	);
	if (headRow === -1) return [];

	const { column, color_index } = commits[wipRow];
	const stops: number[] = [];
	for (let row = wipRow + 1; row < headRow; row++) {
		if (commits[row].column === column) stops.push(row);
	}
	stops.push(headRow);

	return stops.map((stop, i) => ({
		childX: column,
		childY: i === 0 ? wipRow : stops[i - 1],
		parentX: column,
		parentY: stop,
		colorIndex: color_index,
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

/** A line down its own lane takes the lane's color, one a merge brings in takes
 *  the merged branch's, and one that forks off takes the new branch's. */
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
