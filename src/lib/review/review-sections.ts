import type { SessionCommit, Thread } from "../command-replies.js";
import { shortOid } from "../short-oid.js";
import { commitOidForComment } from "./comment-tallies.js";
import { threadLocation } from "./thread-location.js";

export interface ReviewFile {
	readonly path: string;
	readonly threads: Thread[];
}

/**
 * What a group of threads was left on. `uncommitted` is a snapshot of work not
 * yet committed, `current` is a file's own content, which names no commit, and
 * `gone` is a commit the repository no longer has.
 */
export type ReviewGroupKind = "commit" | "gone" | "uncommitted" | "current";

export interface ReviewGroup {
	readonly key: string;
	readonly kind: ReviewGroupKind;
	/** Null only for `current`. */
	readonly commit: SessionCommit | null;
	readonly notes: Thread[];
	readonly files: ReviewFile[];
	/** Notes, then each file's threads, in the order the panel shows them. */
	readonly threads: Thread[];
}

export interface ReviewSection {
	readonly key: string;
	/** The branch the section's commits sit on; null is "not on any branch". */
	readonly branch: string | null;
	readonly isHead: boolean;
	/** The branch's lane colour; null when the graph drew none of its commits. */
	readonly colorIndex: number | null;
	readonly groups: ReviewGroup[];
}

const NO_BRANCH = "";

/** What the sections of a review are gathered from. */
interface ReviewContents {
	readonly threads: readonly Thread[];
	readonly commits: readonly SessionCommit[];
	readonly headBranch: string | null;
}

/**
 * A review's threads gathered the way the panel reads them: by the branch each
 * commit sits on, then by commit in graph order, then by file. Work that is
 * not committed belongs to the checked-out branch.
 */
export function reviewSections(review: ReviewContents): ReviewSection[] {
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
		if (threads.length > 0)
			sections.addToHead(group("uncommitted", commit, threads));
	}
	if (onFiles.length > 0) sections.addToHead(group("current", null, onFiles));

	return sections.inOrder();
}

/** Splits the threads on a file's own content from those on a commit. */
function gathered(threads: readonly Thread[]) {
	const onFiles: Thread[] = [];
	const byCommit = new Map<string, Thread[]>();
	for (const thread of threads) {
		if (thread.content_pin) onFiles.push(thread);
		else append(byCommit, commitOidForComment(thread), thread);
	}

	return { onFiles, byCommit };
}

function append<T>(lists: Map<string, T[]>, key: string, item: T): void {
	const list = lists.get(key);
	if (list) list.push(item);
	else lists.set(key, [item]);
}

/** Takes a commit's threads out, leaving those on commits the review does not
 *  hold. */
function take(byCommit: Map<string, Thread[]>, { oid }: SessionCommit) {
	const threads = byCommit.get(oid) ?? [];
	byCommit.delete(oid);

	return threads;
}

class SectionsBeingBuilt {
	readonly #sections = new Map<string, ReviewSection>();

	constructor(private readonly review: ReviewContents) {}

	addCommit(commit: SessionCommit, threads: Thread[]): void {
		const kind = commit.exists ? "commit" : "gone";
		this.#at(commit.lane_ref?.name ?? NO_BRANCH).groups.push(
			group(kind, commit, threads),
		);
	}

	/** Adds a group to the section of the checked-out branch. */
	addToHead(added: ReviewGroup): void {
		this.#at(this.#headKey()).groups.push(added);
	}

	/** The sections, with the one on no branch last. */
	inOrder(): ReviewSection[] {
		return [...this.#sections.values()].sort(
			(a, b) => Number(a.branch === null) - Number(b.branch === null),
		);
	}

	#at(key: string): ReviewSection {
		const known = this.#sections.get(key);
		if (known) return known;

		const section = { key, ...this.#branchAt(key), groups: [] };
		this.#sections.set(key, section);

		return section;
	}

	#headKey(): string {
		const onHead = this.review.commits.find(
			(commit) => commit.lane_ref?.is_head,
		);
		if (onHead?.lane_ref) return onHead.lane_ref.name;

		const { headBranch } = this.review;
		return headBranch === null ? NO_BRANCH : `refs/heads/${headBranch}`;
	}

	#branchAt(
		key: string,
	): Pick<ReviewSection, "branch" | "isHead" | "colorIndex"> {
		if (key === NO_BRANCH)
			return { branch: null, isHead: false, colorIndex: null };

		const lane = this.review.commits.find(
			(commit) => commit.lane_ref?.name === key,
		)?.lane_ref;
		// The graph drew no commit of the checked-out branch.
		if (!lane)
			return { branch: this.review.headBranch, isHead: true, colorIndex: null };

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
	threads: Thread[],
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

function byFile(threads: Thread[]): ReviewFile[] {
	const files = new Map<string, Thread[]>();
	for (const thread of threads) {
		append(files, threadLocation(thread)?.path ?? "", thread);
	}

	return [...files].map(([path, list]) => ({
		path,
		threads: list.toSorted((a, b) => startLine(a) - startLine(b)),
	}));
}

function startLine(thread: Thread): number {
	return threadLocation(thread)?.start ?? 0;
}
