import type { GraphCommit } from "../../lib/command-replies.js";
import type { OverlayConnection } from "../../lib/graph/active-lanes.js";
import LINK_CASES from "../../lib/graph/link-cases.json";
import { withWipRow } from "../../lib/graph/wip-row.js";
import { makeCommit, makeEdge } from "./factories.js";

interface LinkCase {
	readonly when: string;
	readonly dirty: boolean;
	readonly commits: readonly CaseCommit[];
	readonly links: readonly {
		readonly from: number;
		readonly to: number;
		readonly color: number;
		readonly dashed: boolean;
	}[];
}

interface CaseCommit {
	readonly oid: string;
	readonly column: number;
	readonly color: number;
	/** The colour of the lane that leaves the commit, when it is not its own. */
	readonly laneColor?: number;
	readonly parents?: readonly string[];
	readonly isStash?: boolean;
	readonly inHeadChain?: boolean;
}

/** The links `link-cases.json` states, as the rows and connections of this app. */
export const linkCases: {
	when: string;
	rows: readonly GraphCommit[];
	connections: readonly OverlayConnection[];
}[] = (LINK_CASES as LinkCase[]).map(({ when, dirty, commits, links }) => {
	const loaded = commits.map(commitOf);
	const rows = dirty ? withWipRow(loaded) : loaded;

	return {
		when,
		rows,
		connections: links.map(({ from, to, color, dashed }) => ({
			childX: rows[from].column,
			childY: from,
			parentX: rows[to].column,
			parentY: to,
			colorIndex: color,
			dashed,
		})),
	};
});

function commitOf(commit: CaseCommit): GraphCommit {
	const { oid, column, color, laneColor, parents = [] } = commit;

	return makeCommit({
		oid,
		column,
		color_index: color,
		parent_oids: Array.from(parents),
		is_merge: parents.length > 1,
		is_stash: commit.isStash ?? false,
		in_head_chain: commit.inHeadChain ?? false,
		edges:
			laneColor === undefined
				? []
				: [
						makeEdge({
							edge_type: "Straight",
							from_column: column,
							to_column: column,
							color_index: laneColor,
						}),
					],
	});
}
