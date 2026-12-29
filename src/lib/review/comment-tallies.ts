import type { ReviewSnapshots, Thread } from "../command-replies.js";
import type { TreeNode } from "../files/build-tree.js";
import {
	badgeToneForThread,
	type ReviewFilter,
	type ReviewTally,
	type ReviewTone,
	sumTallies,
	tallyWith,
} from "./review-filter.js";

export type TallyMap = ReadonlyMap<string, ReviewTally>;

export interface CommentTallies {
	readonly byCommit: TallyMap;
	/** Threads on uncommitted changes sit on a snapshot, which has no row. */
	readonly uncommitted: ReviewTally;
	readonly byFile: TallyMap;
	readonly byCurrentFile: TallyMap;
}

export function commitOidForComment(c: Thread): string | null {
	return c.anchor === null ? c.commit_oid : c.anchor.commit_oid;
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
	filter: ReviewFilter,
): CommentTallies {
	const byCommit = new Map<string, ReviewTally>();
	let uncommitted: ReviewTally = {};
	const byFile = new Map<string, ReviewTally>();
	const byCurrentFile = new Map<string, ReviewTally>();

	for (const comment of comments) {
		const tone = badgeToneForThread(comment, filter);
		if (tone === null) continue;

		const { anchor, content_pin } = comment;
		if (content_pin) count(byCurrentFile, content_pin.file_path, tone);

		const oid = commitOidForComment(comment);
		if (oid === null) continue;

		count(byCommit, oid, tone);
		if (isSnapshot(oid, snapshots)) uncommitted = tallyWith(uncommitted, tone);
		if (anchor) {
			count(
				byFile,
				fileTallyKey({ commitOid: oid, filePath: anchor.file_path }),
				tone,
			);
		}
	}

	return { byCommit, uncommitted, byFile, byCurrentFile };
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
