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

/** The WIP row anchors on `in_head_chain`, never `is_head`: a detached HEAD can
 *  stand on a stash's index commit, which is no row, and the WIP row would land
 *  in lane 0, away from its own work. */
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
