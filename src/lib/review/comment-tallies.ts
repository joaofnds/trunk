import type { ReviewSnapshots, Thread } from "../command-replies.js";
import type { TreeNode } from "../files/build-tree.js";
import { WIP_OID } from "../graph/wip-row.js";
import type { ReviewFilter, ReviewTally, ReviewTone } from "../types.js";
import {
	ALL_THREADS,
	badgeToneForThread,
	sumTallies,
	tallyWith,
} from "./review-filter.js";

export type TallyMap = ReadonlyMap<string, ReviewTally>;

interface CommentTallies {
	readonly byCommit: TallyMap;
	readonly byFile: TallyMap;
	readonly byCurrentFile: TallyMap;
}

/** "" for a note with no commit. */
export function commitOidForComment(c: Thread): string {
	if (c.anchor !== null) return c.anchor.commit_oid;
	return c.commit_oid ?? "";
}

export function fileTallyKey({
	commitOid,
	filePath,
}: {
	readonly commitOid: string;
	readonly filePath: string;
}): string {
	return `${commitOid}\0${filePath}`;
}

export function buildCommentTallies(
	comments: readonly Thread[],
	snapshots: ReviewSnapshots,
	filter: ReviewFilter = ALL_THREADS,
): CommentTallies {
	const byCommit = new Map<string, ReviewTally>();
	const byFile = new Map<string, ReviewTally>();
	const byCurrentFile = new Map<string, ReviewTally>();

	for (const comment of comments) {
		const tone = badgeToneForThread(comment, filter);
		if (tone === null) continue;

		const { anchor, content_pin } = comment;
		const oid = commitOidForComment(comment);
		if (content_pin) count(byCurrentFile, content_pin.file_path, tone);
		if (oid !== "") count(byCommit, oid, tone);
		// A thread on uncommitted changes sits on a snapshot, which has no row.
		if (isSnapshot(oid, snapshots)) count(byCommit, WIP_OID, tone);
		if (anchor)
			count(
				byFile,
				fileTallyKey({ commitOid: oid, filePath: anchor.file_path }),
				tone,
			);
	}

	return { byCommit, byFile, byCurrentFile };
}

export function fileTalliesForOid(
	byFile: TallyMap,
	oid: string | null,
): TallyMap {
	const result = new Map<string, ReviewTally>();
	if (oid === null) return result;

	const prefix = fileTallyKey({ commitOid: oid, filePath: "" });
	for (const [key, tally] of byFile) {
		if (key.startsWith(prefix)) result.set(key.slice(prefix.length), tally);
	}
	return result;
}

export function tallyInSubtree(
	nodes: readonly TreeNode[],
	perFileTallies: TallyMap,
): ReviewTally {
	let tally: ReviewTally = {};
	for (const node of nodes) {
		const childTally =
			node.type === "file"
				? perFileTallies.get(node.path)
				: tallyInSubtree(node.children, perFileTallies);
		tally = sumTallies(tally, childTally);
	}
	return tally;
}

function count(
	tallies: Map<string, ReviewTally>,
	key: string,
	tone: ReviewTone,
): void {
	tallies.set(key, tallyWith(tallies.get(key), tone));
}

function isSnapshot(
	oid: string,
	{ working_tree_snapshot, index_snapshot }: ReviewSnapshots,
): boolean {
	return oid === working_tree_snapshot || oid === index_snapshot;
}
