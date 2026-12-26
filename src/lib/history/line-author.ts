import type { Detection, IgnoreLists } from "../command-arguments.js";
import type {
	BlameCommit,
	FileAtCommit as CommitFile,
	Credit,
	CreditRun,
	OriginRefusal,
	UncommittedChangeKind,
} from "../command-replies.js";
import {
	displayPath,
	type FileKey,
	gitPathArgument,
	pathKey,
} from "../files/file-status.js";
import type { ShownLines } from "../files/shown-file.js";
import { safeInvoke } from "../invoke.js";
import { exactLabel, relativeLabel } from "../relative-time.js";
import { shortOid } from "../short-oid.js";
import { TrunkError } from "../trunk-error.js";
import type { FileAtCommit } from "./file-history.js";

export interface LineAuthor {
	readonly commit: string;
	readonly summary: string;
	readonly name: string;
	/** The author date, in seconds since the epoch. */
	readonly time: number;
	readonly sourcePath: FileKey;
	readonly sourceLine: number;
	readonly credit: Credit;
	/** History ends at this commit, as at a shallow clone's edge, so the line may
	 *  be older than it. */
	readonly boundary: boolean;
	/** The file as it stood in the parent the commit changed it from, or null where
	 *  the commit added the file or has no parent. */
	readonly before: FileAtCommit | null;
}

export interface UncommittedChange {
	readonly commit: null;
	readonly change: UncommittedChangeKind;
}

export type LastChange = LineAuthor | UncommittedChange;

const UNCOMMITTED_LABELS: Record<UncommittedChangeKind, string> = {
	staged: "Staged",
	unstaged: "Unstaged",
	untracked: "Untracked",
	stashed: "Stashed",
	keptByReview: "Kept by a review",
};

export function uncommittedLabel(change: UncommittedChange): string {
	return UNCOMMITTED_LABELS[change.change];
}

export function creditLabel(change: LastChange, nowMinute: number): string {
	if (change.commit === null) return uncommittedLabel(change);

	return `${change.name}, ${relativeLabel(change.time, { nowMinute })}`;
}

const WHY_CREDITED: Record<Credit, string | null> = {
	changed: null,
	passed_over_ignored:
		"Passed back over a later commit the repository's ignore list names.",
	unblamable:
		"The repository's ignore list names this commit, and no earlier one holds the line.",
};

export function creditDetail(
	author: LineAuthor,
	zone: { locale?: string; timeZone?: string } = {},
): string {
	const lines = [
		`${author.name}, ${exactLabel(author.time, zone)}`,
		`${shortOid(author.commit)} ${author.summary}`,
		`${displayPath(author.sourcePath)}, line ${author.sourceLine}`,
	];

	const why = WHY_CREDITED[author.credit];
	if (why !== null) lines.push(why);
	if (author.boundary) {
		lines.push("History ends at this commit, so the line may be older.");
	}

	return lines.join("\n");
}

export interface BlameOptions {
	readonly ignoreLists: IgnoreLists;
	readonly detection: Detection;
}

export class IgnoreListRefused extends Error {}

const REFUSALS: Record<OriginRefusal, { label: string; detail: string }> = {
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
	checkoutLinesDiffer: {
		label: "Lines differ on disk",
		detail:
			"This file on disk has another count of lines than the file Git stores, so its lines cannot be matched.",
	},
};

export function refusalLabel(reason: OriginRefusal): string {
	return REFUSALS[reason].label;
}

export function refusalDetail(reason: OriginRefusal): string {
	return REFUSALS[reason].detail;
}

export type Credits =
	| { readonly status: "credited"; readonly changes: readonly LastChange[] }
	| { readonly status: "refused"; readonly reason: OriginRefusal };

export interface LineAuthors {
	creditsOf(shown: ShownLines): Promise<Credits>;
}

export class GitLineAuthors implements LineAuthors {
	readonly #repoPath: string;
	readonly #options: () => BlameOptions;

	constructor(repoPath: string, options: () => BlameOptions) {
		this.#repoPath = repoPath;
		this.#options = options;
	}

	async creditsOf(shown: ShownLines): Promise<Credits> {
		const { ignoreLists, detection } = this.#options();
		const credits = await safeInvoke("line_credits", {
			path: this.#repoPath,
			side: shown.side,
			filePath: gitPathArgument(shown.path),
			lines: shown.lines,
			ignoreWhitespace: shown.ignoreWhitespace,
			shownId: shown.shownId,
			ignoreLists,
			detection,
		}).catch((e: unknown) => {
			if (e instanceof TrunkError && e.code === "blame_ignore_list") {
				throw new IgnoreListRefused(e.message);
			}

			throw e;
		});
		if (credits.status === "refused") return credits;

		const changes = credits.runs.flatMap((run) =>
			linesOf(run, credits.commits),
		);
		return { status: "credited", changes };
	}
}

function linesOf(
	run: CreditRun,
	commits: Readonly<Record<string, BlameCommit>>,
): LastChange[] {
	if (run.kind === "uncommitted") {
		const change: UncommittedChange = { commit: null, change: run.change };
		return Array.from({ length: run.count }, () => change);
	}

	const commit = commits[run.commit];
	if (commit === undefined) {
		throw new Error(`git named no commit ${run.commit}`);
	}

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

function fileBefore(before: CommitFile | undefined): FileAtCommit | null {
	if (before === undefined) return null;

	return {
		commit: before.commit,
		path: pathKey(before.path, before.path_bytes),
	};
}
