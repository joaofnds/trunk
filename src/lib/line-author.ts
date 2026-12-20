import type { FileAtCommit } from "./file-history.js";
import { displayPath, pathKey } from "./file-status.js";
import { isTrunkError, safeInvoke } from "./invoke.js";
import { exactLabel, relativeLabel } from "./relative-time.js";
import type { RevSpec } from "./rev-spec.js";

/** Why a commit holds a line's credit: it changed the line, the credit passed back
 *  over a later commit the repository's ignore list names, or the ignore list names
 *  this commit and no earlier one holds the line. */
export type BlameCredit = "changed" | "passed_over_ignored" | "unblamable";

/** The commit that last changed one line, who wrote it and when, and where the
 *  line's text stood in that commit. */
export interface LineAuthor {
	readonly commit: string;
	readonly summary: string;
	readonly name: string;
	/** The author date, in seconds since the epoch. */
	readonly time: number;
	/** The path key the file had in that commit. */
	readonly sourcePath: string;
	readonly sourceLine: number;
	readonly credit: BlameCredit;
	/** History ends at this commit, as at a shallow clone's edge, so the line may
	 *  be older than it. */
	readonly boundary: boolean;
	/** The file as it stood in the parent the commit changed it from, or null where
	 *  the commit added the file or has no parent. */
	readonly before: FileAtCommit | null;
}

/** The uncommitted change that wrote a line, which no commit holds: staged
 *  in the index, unstaged in the working tree, a file Git does not track, a
 *  stash's saved work, or what a review's snapshot keeps. */
export type UncommittedChangeKind =
	| "staged"
	| "unstaged"
	| "untracked"
	| "stashed"
	| "keptByReview";

/** A line an uncommitted change wrote. */
export interface UncommittedChange {
	readonly commit: null;
	readonly change: UncommittedChangeKind;
}

/** The last change to a line: the commit that made it, with its author, or a
 *  change not committed yet. */
export type LastChange = LineAuthor | UncommittedChange;

const UNCOMMITTED_LABELS: Record<UncommittedChangeKind, string> = {
	staged: "Staged",
	unstaged: "Unstaged",
	untracked: "Untracked",
	stashed: "Stashed",
	keptByReview: "Kept by a review",
};

/** The uncommitted change that wrote a line, as the credit names it. */
export function uncommittedLabel(change: UncommittedChange): string {
	return UNCOMMITTED_LABELS[change.change];
}

/** The author and how long ago they wrote the line, as the credit shows it, or
 *  the uncommitted change that wrote it. */
export function creditLabel(change: LastChange, nowMinute: number): string {
	if (change.commit === null) return uncommittedLabel(change);

	return `${change.name}, ${relativeLabel(change.time, nowMinute)}`;
}

const WHY_CREDITED: Record<BlameCredit, string | null> = {
	changed: null,
	passed_over_ignored:
		"Passed back over a later commit the repository's ignore list names.",
	unblamable:
		"The repository's ignore list names this commit, and no earlier one holds the line.",
};

/** What the credit shows on hover and focus, a line each: the exact time, the
 *  commit, where the text stood in it, and why that commit holds the credit
 *  where it is not simply the one that changed the line. */
export function creditDetail(
	author: LineAuthor,
	zone: { locale?: string; timeZone?: string } = {},
): string {
	const lines = [
		`${author.name}, ${exactLabel(author.time, zone)}`,
		`${author.commit.slice(0, 7)} ${author.summary}`,
		`${displayPath(author.sourcePath)}, line ${author.sourceLine}`,
	];

	const why = WHY_CREDITED[author.credit];
	if (why !== null) lines.push(why);
	if (author.boundary)
		lines.push("History ends at this commit, so the line may be older.");

	return lines.join("\n");
}

/** The lists of commits blame passes over, crediting each line they changed to
 *  the commit before them: the ones the user's git configuration names, and the
 *  repository's root `.git-blame-ignore-revs`. */
export interface IgnoreLists {
	readonly configured: boolean;
	readonly root: boolean;
}

/** The changes blame looks past to the commit that wrote a line's text, each
 *  off as in a plain `git blame`. */
export interface Detection {
	/** Changes that only changed whitespace. */
	readonly ignoreWhitespace: boolean;
	/** Lines moved or copied within the file. */
	readonly moves: boolean;
	/** Lines moved or copied from other files the same commit changed. */
	readonly copies: boolean;
}

/** How blame reads the lines of one repository: the ignore lists it applies and
 *  the changes it looks past. */
export interface BlameOptions {
	readonly ignoreLists: IgnoreLists;
	readonly detection: Detection;
}

/** Git refused an ignore list, as one it cannot open or read, and would blame
 *  without the lists. */
export class IgnoreListRefused extends Error {}

/** Why no line of a file shown can be credited, said instead of a guess. */
export type Refusal =
	| "binary"
	| "submodule"
	| "symlink"
	| "pathNotUtf8"
	| "tooLarge"
	| "conflicted"
	| "filterDriver"
	| "workingTreeEncoding"
	| "identCleanedDifferently";

const REFUSALS: Record<Refusal, { label: string; detail: string }> = {
	binary: {
		label: "Binary file",
		detail: "This file is binary, so it has no lines to credit.",
	},
	submodule: {
		label: "Submodule",
		detail:
			"A submodule is a commit of another repository, with no lines to credit.",
	},
	symlink: {
		label: "Symbolic link",
		detail: "A symbolic link holds only the path it points to.",
	},
	pathNotUtf8: {
		label: "Path not UTF-8",
		detail:
			"This file's path, or a path it had, is not UTF-8, which Trunk cannot follow.",
	},
	tooLarge: {
		label: "File too large",
		detail: "This file is too large for Trunk to name who wrote each line.",
	},
	conflicted: {
		label: "Conflicted file",
		detail:
			"This file is conflicted, and only the merge editor shows its lines.",
	},
	filterDriver: {
		label: "Filtered file",
		detail:
			"Git runs this file through a filter driver, such as Git LFS, that Trunk cannot run.",
	},
	workingTreeEncoding: {
		label: "Re-encoded file",
		detail:
			"Git stores this file in another encoding than the working tree, which Trunk cannot decode.",
	},
	identCleanedDifferently: {
		label: "Expanded $Id$",
		detail:
			"Trunk cannot collapse this file's $Id$ keywords exactly as Git does.",
	},
};

/** Why no line of a file can be credited, in a few words. */
export function refusalLabel(reason: Refusal): string {
	return REFUSALS[reason].label;
}

/** Why no line of a file can be credited, in a sentence. */
export function refusalDetail(reason: Refusal): string {
	return REFUSALS[reason].detail;
}

/** Lines `first` to `last` of the file one side of a view shows, with what the
 *  view drew them from. */
export interface CreditSpan {
	readonly side: Exclude<RevSpec, { type: "empty" }>;
	/** The path on that side, as bytes where git holds it as bytes. */
	readonly path: string | number[];
	readonly first: number;
	readonly last: number;
	/** The id of the version the view drew, where it knows it, so a file that
	 *  changed since fails rather than crediting lines the view does not show. */
	readonly shownId: string | null;
	/** Whether the view's diffs ignore whitespace, which decides the lines an
	 *  uncommitted change wrote. */
	readonly ignoreWhitespace: boolean;
}

/** The last change to each line of a span, in line order, or why no line of
 *  its file can be credited. */
export type Credits =
	| { readonly status: "credited"; readonly changes: readonly LastChange[] }
	| { readonly status: "refused"; readonly reason: Refusal };

/** Where the authors of lines are looked up. */
export interface LineAuthors {
	creditsOf(span: CreditSpan): Promise<Credits>;
}

/** Authors as the user's own git blames them in the repository at `repoPath`,
 *  with the options `options` gives when asked. */
export class GitLineAuthors implements LineAuthors {
	readonly #repoPath: string;
	readonly #options: () => BlameOptions;

	constructor(repoPath: string, options: () => BlameOptions) {
		this.#repoPath = repoPath;
		this.#options = options;
	}

	async creditsOf(span: CreditSpan): Promise<Credits> {
		const { ignoreLists, detection } = this.#options();
		const credits = await safeInvoke<WireCredits>("line_credits", {
			path: this.#repoPath,
			side: span.side,
			filePath: span.path,
			first: span.first,
			last: span.last,
			ignoreWhitespace: span.ignoreWhitespace,
			shownId: span.shownId,
			ignoreLists,
			detection,
		}).catch((e: unknown) => {
			if (isTrunkError(e) && e.code === "blame_ignore_list")
				throw new IgnoreListRefused(e.message);
			throw e;
		});
		if (credits.status === "refused") return credits;

		const changes = credits.runs.flatMap((run) =>
			linesOf(run, credits.commits),
		);
		return { status: "credited", changes };
	}
}

/** The last change to each line of `run`, whose text stood on consecutive
 *  lines. */
function linesOf(
	run: WireRun,
	commits: Record<string, WireCommit>,
): LastChange[] {
	if (run.kind === "uncommitted") {
		const change: UncommittedChange = { commit: null, change: run.change };
		return Array.from({ length: run.count }, () => change);
	}

	const commit = commits[run.commit];
	if (commit === undefined)
		throw new Error(`git named no commit ${run.commit}`);

	return Array.from({ length: run.count }, (_, offset) => ({
		commit: run.commit,
		summary: commit.summary,
		name: commit.author_name,
		time: commit.author_timestamp,
		sourcePath: pathKey(run.source_path, run.source_path_bytes),
		sourceLine: run.source_line + offset,
		credit: run.credit,
		boundary: commit.boundary,
		before: fileBefore(run.before),
	}));
}

function fileBefore(before: FileBefore | undefined): FileAtCommit | null {
	if (before === undefined) return null;

	return {
		commit: before.commit,
		path: pathKey(before.path, before.path_bytes),
	};
}

/** What `line_credits` returns. */
type WireCredits =
	| {
			status: "credited";
			runs: WireRun[];
			commits: Record<string, WireCommit>;
	  }
	| { status: "refused"; reason: Refusal };

type WireRun =
	| {
			line: number;
			count: number;
			kind: "committed";
			commit: string;
			source_path: string;
			source_path_bytes?: number[];
			source_line: number;
			credit: BlameCredit;
			before?: FileBefore;
	  }
	| {
			line: number;
			count: number;
			kind: "uncommitted";
			change: UncommittedChangeKind;
	  };

interface FileBefore {
	commit: string;
	path: string;
	path_bytes?: number[];
}

interface WireCommit {
	summary: string;
	author_name: string;
	author_email: string;
	author_timestamp: number;
	committer_name: string;
	committer_email: string;
	committer_timestamp: number;
	boundary: boolean;
}
