import type { BlameSpan, BlameTarget } from "./blame-target.js";
import type { FileAtCommit } from "./file-history.js";
import { displayPath, pathKey } from "./file-status.js";
import { isTrunkError, safeInvoke } from "./invoke.js";
import { exactLabel, relativeLabel } from "./relative-time.js";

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

/** A change to a line that no commit holds: staged in the index, or only in
 *  the working tree, as the repository holds it now or as a stash saved it,
 *  or in no layer anything kept, as a review's snapshot holds it. */
export interface UncommittedChange {
	readonly commit: null;
	readonly layer: "staged" | "unstaged" | null;
	readonly stashed: boolean;
}

/** The last change to a line: the commit that made it, with its author, or a
 *  change not committed yet. */
export type LastChange = LineAuthor | UncommittedChange;

export const UNSTAGED_CHANGE: UncommittedChange = {
	commit: null,
	layer: "unstaged",
	stashed: false,
};
const STAGED_CHANGE: UncommittedChange = {
	commit: null,
	layer: "staged",
	stashed: false,
};

/** A change a review's snapshot keeps. A snapshot of the working tree holds
 *  staged and unstaged changes alike, and nothing records which was which. */
export const SNAPSHOT_CHANGE: UncommittedChange = {
	commit: null,
	layer: null,
	stashed: false,
};

/** What holds a change no commit does, as the credit names it. */
export function uncommittedName(change: UncommittedChange): string {
	return change.stashed ? "Stashed" : "Uncommitted";
}

/** What holds a change no commit does, and the layer it is in where one was
 *  kept. */
export function uncommittedLabel(change: UncommittedChange): string {
	const name = uncommittedName(change);
	if (change.layer === null) return name;

	return `${name}, ${change.layer}`;
}

/** The author and how long ago they wrote the line, as the credit shows it, or
 *  the layer of a change no commit holds. */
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

/** Where the authors of lines are looked up. */
export interface LineAuthors {
	authorOf(target: BlameTarget): Promise<LastChange>;
	/** The last change to each line of `span`, in line order. */
	authorsOf(span: BlameSpan): Promise<readonly LastChange[]>;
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

	async authorOf(target: BlameTarget): Promise<LastChange> {
		const [author] = await this.authorsOf({
			rev: target.rev,
			path: target.path,
			first: target.line,
			last: target.line,
		});
		if (author === undefined) throw new Error("git blamed no line");

		return author;
	}

	async authorsOf(span: BlameSpan): Promise<readonly LastChange[]> {
		const { ignoreLists, detection } = this.#options();
		const blame = await safeInvoke<Blame>("blame_lines", {
			path: this.#repoPath,
			rev: span.rev,
			filePath: span.path,
			first: span.first,
			last: span.last,
			ignoreLists,
			detection,
		}).catch((e: unknown) => {
			if (isTrunkError(e) && e.code === "blame_ignore_list")
				throw new IgnoreListRefused(e.message);
			throw e;
		});

		return blame.runs.flatMap((run) => linesOf(run, blame.commits));
	}
}

/** The change no commit holds that each commit keeping local work stands
 *  for, by oid, as a stash's own commits keep the working tree and the index. */
export type LocalCommits = ReadonlyMap<string, UncommittedChange>;

/** Authors as `authors` names them, save that a line a commit keeping local
 *  work holds reads as the change that commit stands for. Git records who made
 *  such a commit and when, which says nothing of who wrote the line. */
export class LocalLineAuthors implements LineAuthors {
	readonly #authors: LineAuthors;
	readonly #local: () => LocalCommits;

	constructor(authors: LineAuthors, local: () => LocalCommits) {
		this.#authors = authors;
		this.#local = local;
	}

	async authorOf(target: BlameTarget): Promise<LastChange> {
		return this.#placed(await this.#authors.authorOf(target));
	}

	async authorsOf(span: BlameSpan): Promise<readonly LastChange[]> {
		const changes = await this.#authors.authorsOf(span);
		return changes.map((change) => this.#placed(change));
	}

	#placed(change: LastChange): LastChange {
		if (change.commit === null) return change;

		return this.#local().get(change.commit) ?? change;
	}
}

/** The last change to each line of `run`, whose text stood on consecutive
 *  lines. A run no commit holds is staged, since the index is the only version
 *  blamed that holds text no commit does. */
function linesOf(
	run: BlameRun,
	commits: Record<string, BlameCommit>,
): LastChange[] {
	const oid = run.commit;
	if (oid === null)
		return Array.from({ length: run.count }, () => STAGED_CHANGE);

	const commit = commits[oid];
	if (commit === undefined) throw new Error(`git named no commit ${oid}`);

	return Array.from({ length: run.count }, (_, offset) => ({
		commit: oid,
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

/** What `blame_lines` returns. */
interface Blame {
	runs: BlameRun[];
	commits: Record<string, BlameCommit>;
}

interface BlameRun {
	line: number;
	count: number;
	commit: string | null;
	source_path: string;
	source_path_bytes?: number[];
	source_line: number;
	credit: BlameCredit;
	before?: FileBefore;
}

interface FileBefore {
	commit: string;
	path: string;
	path_bytes?: number[];
}

interface BlameCommit {
	summary: string;
	author_name: string;
	author_email: string;
	author_timestamp: number;
	committer_name: string;
	committer_email: string;
	committer_timestamp: number;
	boundary: boolean;
}
