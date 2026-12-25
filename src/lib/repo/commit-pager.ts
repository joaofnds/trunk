import type { GraphCommit } from "../command-replies.js";

/** Where a commit stands among the graph's commits, newest first, and the
 *  commits around it. */
export interface CommitPager {
	/** Counted from 1. */
	readonly index: number;
	/** How many commits are loaded. */
	readonly total: number;
	/** Whether older commits are not loaded yet. */
	readonly hasMore: boolean;
	readonly newerOid: string | null;
	readonly olderOid: string | null;
	readonly childOids: readonly string[];
}

interface LoadedCommits {
	readonly commits: readonly GraphCommit[];
	readonly hasMore: boolean;
}

/** The pager at `oid`, or null when no loaded commit has that id. */
export function pagerAt(
	oid: string,
	{ commits, hasMore }: LoadedCommits,
): CommitPager | null {
	const row = commits.findIndex((commit) => commit.oid === oid);
	if (row === -1) return null;

	return {
		index: row + 1,
		total: commits.length,
		hasMore,
		newerOid: row === 0 ? null : commits[row - 1].oid,
		olderOid: commits.at(row + 1)?.oid ?? null,
		childOids: commits
			.filter((commit) => commit.parent_oids.includes(oid))
			.map((commit) => commit.oid),
	};
}
