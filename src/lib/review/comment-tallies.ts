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

/** The threads each review badge in the window counts, by state. A commit's
 *  tally is the sum of its files' and its notes', since every badge reads the
 *  one projection. */
export interface CommentTallies {
	readonly byCommit: TallyMap;
	/** Keyed by `fileTallyKey`. Leaves out notes, which sit on no file. */
	readonly byFile: TallyMap;
	/** Threads on a file's own content, which names no commit, by path. */
	readonly byCurrentFile: TallyMap;
}

/** The commit a comment is located through: a line comment's anchor, or a
 *  note's own commit_oid. "" for a note with no commit (never keyed into a map). */
export function commitOidForComment(c: Thread): string {
	if (c.anchor !== null) return c.anchor.commit_oid;
	return c.commit_oid ?? "";
}

/** A file path can't contain NUL, so it's an unambiguous separator. */
export function fileTallyKey(commitOid: string, filePath: string): string {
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
		if (anchor) count(byFile, fileTallyKey(oid, anchor.file_path), tone);
	}

	return { byCommit, byFile, byCurrentFile };
}

/** The tallies of one commit's files, by path. Empty without a commit, as when
 *  no snapshot was taken yet. */
export function fileTalliesForOid(
	byFile: TallyMap,
	oid: string | null,
): TallyMap {
	const result = new Map<string, ReviewTally>();
	if (oid === null) return result;

	const prefix = fileTallyKey(oid, "");
	for (const [key, tally] of byFile) {
		if (key.startsWith(prefix)) result.set(key.slice(prefix.length), tally);
	}
	return result;
}

/** The tallies of every file under `nodes` summed, for a collapsed directory's
 *  badge. */
export function tallyInSubtree(
	nodes: TreeNode[],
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
