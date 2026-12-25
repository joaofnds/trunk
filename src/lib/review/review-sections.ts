import { appendToList } from "../append-to-list.js";
import type { SessionCommit, Thread } from "../command-replies.js";
import { shortOid } from "../short-oid.js";
import { commitOidForComment } from "./comment-tallies.js";
import { threadLocation } from "./thread-location.js";

export interface ReviewFile {
	readonly path: string;
	readonly threads: readonly Thread[];
}

/**
 * What a group of threads was left on. `uncommitted` is a snapshot of work not
 * yet committed, `current` is a file's own content, which names no commit, and
 * `gone` is a commit the repository no longer has.
 */
type ReviewGroupKind = "commit" | "gone" | "uncommitted" | "current";

export interface ReviewGroup {
	readonly key: string;
	readonly kind: ReviewGroupKind;
	/** Null only for `current`. */
	readonly commit: SessionCommit | null;
	readonly notes: readonly Thread[];
	readonly files: readonly ReviewFile[];
	/** Notes, then each file's threads, in the order the panel shows them. */
	readonly threads: readonly Thread[];
}

export interface ReviewSection {
	readonly key: string | null;
	/** The branch the section's commits sit on; null is "not on any branch". */
	readonly branch: string | null;
	readonly isHead: boolean;
	/** The branch's lane colour; null when the graph drew none of its commits. */
	readonly colorIndex: number | null;
	readonly groups: readonly ReviewGroup[];
}

/** What the sections of a review are gathered from. */
interface SectionedReview {
	readonly threads: readonly Thread[];
	readonly commits: readonly SessionCommit[];
	readonly headBranch: string | null;
}

/**
 * A review's threads gathered the way the panel reads them: by the branch each
 * commit sits on, then by commit in graph order, then by file. Work that is
 * not committed belongs to the checked-out branch.
 */
export function reviewSections(review: SectionedReview): ReviewSection[] {
	const { byCommit, onFiles } = gathered(review.threads);
	const sections = new SectionsBeingBuilt(review);

	for (const commit of review.commits) {
		if (!commit.is_snapshot) sections.addCommit(commit, take(byCommit, commit));
	}
	const uncommitted = review.commits
		.filter(({ is_snapshot }) => is_snapshot)
		.map((commit) => ({ commit, threads: take(byCommit, commit) }));

	for (const [oid, threads] of byCommit) {
		sections.addCommit(outsideTheReview(oid), threads);
	}
	for (const { commit, threads } of uncommitted) {
		if (threads.length > 0) {
			sections.addToHead(group("uncommitted", commit, threads));
		}
	}
	if (onFiles.length > 0) sections.addToHead(group("current", null, onFiles));

	return sections.inOrder();
}

/** Splits the threads on a file's own content, which name no commit, from those on a
 *  commit. */
function gathered(threads: readonly Thread[]) {
	const onFiles: Thread[] = [];
	const byCommit = new Map<string, Thread[]>();
	for (const thread of threads) {
		const oid = commitOidForComment(thread);
		if (oid === null) onFiles.push(thread);
		else appendToList(byCommit, oid, thread);
	}

	return { onFiles, byCommit };
}

/** Takes a commit's threads out, leaving those on commits the review does not
 *  hold. */
function take(
	byCommit: Map<string, readonly Thread[]>,
	{ oid }: SessionCommit,
) {
	const threads = byCommit.get(oid) ?? [];
	byCommit.delete(oid);

	return threads;
}

class SectionsBeingBuilt {
	readonly #groups = new Map<string | null, ReviewGroup[]>();

	constructor(private readonly review: SectionedReview) {}

	addCommit(commit: SessionCommit, threads: readonly Thread[]): void {
		const kind = commit.exists ? "commit" : "gone";
		const branch = commit.lane_ref?.name ?? null;
		appendToList(this.#groups, branch, group(kind, commit, threads));
	}

	/** Adds a group to the section of the checked-out branch. */
	addToHead(added: ReviewGroup): void {
		appendToList(this.#groups, this.#headKey(), added);
	}

	/** The sections, with the one on no branch last. */
	inOrder(): ReviewSection[] {
		return Array.from(this.#groups)
			.map(([key, groups]) => ({ key, ...this.#branchAt(key), groups }))
			.sort((a, b) => Number(a.branch === null) - Number(b.branch === null));
	}

	#headKey(): string | null {
		const onHead = this.review.commits.find(
			(commit) => commit.lane_ref?.is_head,
		);
		if (onHead?.lane_ref) return onHead.lane_ref.name;

		const headBranch = this.review.headBranch;
		return headBranch === null ? null : `refs/heads/${headBranch}`;
	}

	#branchAt(
		key: string | null,
	): Pick<ReviewSection, "branch" | "isHead" | "colorIndex"> {
		if (key === null) {
			return { branch: null, isHead: false, colorIndex: null };
		}

		const lane = this.review.commits.find(
			(commit) => commit.lane_ref?.name === key,
		)?.lane_ref;
		// The graph drew no commit of the checked-out branch.
		if (!lane) {
			return { branch: this.review.headBranch, isHead: true, colorIndex: null };
		}

		return {
			branch: lane.short_name,
			isHead: lane.is_head,
			colorIndex: lane.color_index,
		};
	}
}

function outsideTheReview(oid: string): SessionCommit {
	return {
		oid,
		short_oid: shortOid(oid),
		summary: "",
		is_snapshot: false,
		lane_ref: null,
		color_index: null,
		author_timestamp: null,
		exists: true,
		picked: false,
	};
}

function group(
	kind: ReviewGroupKind,
	commit: SessionCommit | null,
	threads: readonly Thread[],
): ReviewGroup {
	const notes = threads.filter((t) => t.anchor === null && !t.content_pin);
	const files = byFile(threads.filter((t) => !notes.includes(t)));

	return {
		key: commit === null ? kind : `${kind}:${commit.oid}`,
		kind,
		commit,
		notes,
		files,
		threads: [...notes, ...files.flatMap((file) => file.threads)],
	};
}

function byFile(threads: readonly Thread[]): ReviewFile[] {
	const files = new Map<string, Thread[]>();
	for (const thread of threads) {
		appendToList(files, threadLocation(thread)?.path ?? "", thread);
	}

	return Array.from(files).map(([path, list]) => ({
		path,
		threads: list.toSorted((a, b) => startLine(a) - startLine(b)),
	}));
}

function startLine(thread: Thread): number {
	return threadLocation(thread)?.start ?? 0;
}
