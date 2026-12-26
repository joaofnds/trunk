import type { GraphCommit } from "../command-replies.js";

export interface CommitPager {
	/** Counted from 1. */
	readonly index: number;
	readonly total: number;
	readonly hasMore: boolean;
	readonly newerOid: string | null;
	readonly olderOid: string | null;
	readonly childOids: readonly string[];
}

/** How a pane on a commit steps to the ones beside it in the history. */
export interface CommitSteps {
	/** The place of the commit on show. */
	readonly shown: CommitPager | null;
	/** Where the next step starts, which is past the commit on show while the one
	 *  already stepped to is still being read. */
	readonly from: CommitPager | null;
	/** Whether J and K step too. */
	readonly keys: boolean;
	readonly goTo: (oid: string) => void;
}

interface LoadedCommits {
	readonly commits: readonly GraphCommit[];
	readonly hasMore: boolean;
}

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
		newerOid: commits[row - 1]?.oid ?? null,
		olderOid: commits[row + 1]?.oid ?? null,
		childOids: commits
			.filter((commit) => commit.parent_oids.includes(oid))
			.map((commit) => commit.oid),
	};
}
