import type { GraphCommit } from "../command-replies.js";

export class WipRow {
	readonly column: number;
	readonly colorIndex: number;

	constructor(headCommit: GraphCommit | undefined) {
		this.column = headCommit?.column ?? 0;
		this.colorIndex = headCommit?.color_index ?? 0;
	}
}

export type GraphRow = GraphCommit | WipRow;

/**
 * The rows the graph renders while the worktree is dirty: the loaded commits, with a
 * WIP row prepended at the head-chain column. The row names no message or count, which
 * change far more often than the rows do.
 *
 * Stash rows arrive from the backend already carrying lane data, so this is the
 * only row the frontend synthesises. The anchor is `in_head_chain`, never
 * `is_head`: a detached HEAD (mid-rebase, or after checking out a sha) carries
 * no `is_head` row and the WIP row would land in lane 0, away from its own work.
 */
export function withWipRow(
	commits: readonly GraphCommit[],
): readonly GraphRow[] {
	const headCommit = commits.find((commit) => commit.in_head_chain);

	return [new WipRow(headCommit), ...commits];
}

export function indexOfCommit(
	rows: readonly GraphRow[],
	isSought: (commit: GraphCommit) => boolean,
): number {
	return rows.findIndex((row) => !(row instanceof WipRow) && isSought(row));
}
