import type { BlameSpan, BlameTarget } from "./blame-target.js";
import type { FileAtCommit } from "./file-history.js";
import { displayPath, pathKey } from "./file-status.js";
import { safeInvoke } from "./invoke.js";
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

/** The author and how long ago they wrote the line, as the credit shows it. */
export function creditLabel(author: LineAuthor, nowMinute: number): string {
	return `${author.name}, ${relativeLabel(author.time, nowMinute)}`;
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

/** Where the authors of lines are looked up. */
export interface LineAuthors {
	authorOf(target: BlameTarget): Promise<LineAuthor>;
	/** Who last changed each line of `span`, in line order. */
	authorsOf(span: BlameSpan): Promise<readonly LineAuthor[]>;
}

/** Authors as the user's own git blames them in the repository at `repoPath`. */
export class GitLineAuthors implements LineAuthors {
	readonly #repoPath: string;

	constructor(repoPath: string) {
		this.#repoPath = repoPath;
	}

	async authorOf(target: BlameTarget): Promise<LineAuthor> {
		const [author] = await this.authorsOf({
			commit: target.commit,
			path: target.path,
			first: target.line,
			last: target.line,
		});
		if (author === undefined) throw new Error("git blamed no line");

		return author;
	}

	async authorsOf(span: BlameSpan): Promise<readonly LineAuthor[]> {
		const blame = await safeInvoke<Blame>("blame_lines", {
			path: this.#repoPath,
			rev: { type: "commit", oid: span.commit },
			filePath: span.path,
			first: span.first,
			last: span.last,
		});

		return blame.runs.flatMap((run) => linesOf(run, blame.commits));
	}
}

/** The author of each line of `run`, whose text stood on consecutive lines. */
function linesOf(
	run: BlameRun,
	commits: Record<string, BlameCommit>,
): LineAuthor[] {
	const oid = run.commit;
	if (oid === null)
		throw new Error("git blamed a commit's lines as not committed yet");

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
