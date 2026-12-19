import {
	type CharacterHistory,
	type ChosenReading,
	changesOf,
	type SelectedCharacters,
	traceCharacters,
} from "./character-history.js";
import { displayPath, gitPathArgument, pathKey } from "./file-status.js";
import { safeInvoke } from "./invoke.js";
import { type BlameOptions, GitLineAuthors } from "./line-author.js";
import type { DiffHunk, FileDiff, RevisionFile } from "./types.js";

/** A file as one commit holds it. */
export interface FileAtCommit {
	readonly commit: string;
	/** The file's path key in that commit. */
	readonly path: string;
}

/** A run of a file's lines, numbered from 1, the first and the last included. */
export interface LineSpan {
	readonly first: number;
	readonly last: number;
}

/** What a history lists the changes to: a file as one commit holds it, from that
 *  commit back, and only the changes to `lines` of it, or to `characters` of
 *  one line, where it names them, following the readings `chosen` for the
 *  possible matches their trace meets. */
export type HistoryScope = FileAtCommit &
	(
		| {
				readonly lines?: LineSpan;
				readonly characters?: undefined;
				readonly chosen?: undefined;
		  }
		| {
				readonly lines?: undefined;
				readonly characters: SelectedCharacters;
				readonly chosen?: readonly ChosenReading[];
		  }
	);

/** One line a line history follows, as a change left it. */
export interface FollowedLine {
	/** Where the line stood in the file the change left, numbered from 1. */
	readonly number: number;
	readonly text: string;
	/** The change wrote this line, where it left the others as they were. */
	readonly written: boolean;
}

/** What one commit did to the file. A renamed or copied file names, by path key,
 *  where it came from and whether its text changed as well. */
export type Change =
	| {
			readonly kind:
				| "added"
				| "edited"
				| "mode_changed"
				| "deleted"
				| "type_changed";
	  }
	| {
			readonly kind: "renamed" | "copied";
			readonly oldPath: string;
			readonly edited: boolean;
	  };

const EVENTS = {
	added: "Added",
	edited: null,
	mode_changed: "Mode changed",
	deleted: "Deleted",
	type_changed: "Type changed",
} as const;

/** What the commit did to the file, in words, or null for an edit to its text,
 *  which is what most commits do. */
export function changeEvent(change: Change): string | null {
	if (change.kind !== "renamed" && change.kind !== "copied")
		return EVENTS[change.kind];

	const moved = change.kind === "renamed" ? "Renamed" : "Copied";
	const event = `${moved} from ${displayPath(change.oldPath)}`;
	return change.edited ? `${event}, and edited` : event;
}

/** One commit that changed the file, who wrote it and when, and the path key the
 *  file had in that commit. */
export interface FileChange {
	readonly commit: string;
	readonly summary: string;
	readonly authorName: string;
	/** The author date, in seconds since the epoch. */
	readonly authorTime: number;
	readonly path: string;
	readonly change: Change;
	/** In the history of a run of the file's lines, those lines as the commit left
	 *  them, none where a merge changed them while joining its parents. Null in the
	 *  history of the whole file. */
	readonly lines: readonly FollowedLine[] | null;
}

/** The changes whose subject, author or SHA holds the query, ignoring case and
 *  the spaces around it, in the order given. A blank query keeps them all. */
export function changesMatching(
	query: string,
	changes: readonly FileChange[],
): readonly FileChange[] {
	const sought = query.trim().toLowerCase();
	if (sought === "") return changes;

	return changes.filter((change) =>
		[change.summary, change.authorName, change.commit].some((field) =>
			field.toLowerCase().includes(sought),
		),
	);
}

/** A run of a file's changes, newest first, and whether older ones follow it. */
export interface FileHistoryPage {
	readonly changes: readonly FileChange[];
	readonly more: boolean;
	/** Where the scope names characters, the history of each of them. */
	readonly trace?: CharacterHistory;
}

/** Where a file's history is read, and the files each commit in it changed. */
export interface FileHistories {
	/** The changes `scope` names from its commit back, after the `skip` newest. */
	pageOf(scope: HistoryScope, skip: number): Promise<FileHistoryPage>;
	/** The files `commit` changed against its first parent, with no content read. */
	filesOf(commit: string): Promise<readonly FileDiff[]>;
	/** Every file the tree of `commit` holds, sorted by path. */
	filesAt(commit: string): Promise<readonly RevisionFile[]>;
	/** The hunks that take the file from how `base` held it, under its path there,
	 *  to `file`, read with no context lines. None where its text reads the same. */
	hunksBetween(base: string, file: FileAtCommit): Promise<readonly DiffHunk[]>;
}

/** Blame with nothing looked past, so each line it names holds the text the trace
 *  of characters asked about. */
const PLAIN_BLAME: BlameOptions = {
	ignoreLists: { configured: false, root: false },
	detection: { ignoreWhitespace: false, moves: false, copies: false },
};

/** File histories as the user's own git follows them in the repository at `repoPath`. */
export class GitFileHistories implements FileHistories {
	readonly #repoPath: string;

	constructor(repoPath: string) {
		this.#repoPath = repoPath;
	}

	async pageOf(scope: HistoryScope, skip: number): Promise<FileHistoryPage> {
		if (scope.characters !== undefined) {
			const trace = await traceCharacters(
				{
					file: { commit: scope.commit, path: scope.path },
					...scope.characters,
				},
				{
					authors: new GitLineAuthors(this.#repoPath, () => PLAIN_BLAME),
					histories: this,
				},
				scope.chosen,
			);
			return { changes: changesOf(trace), more: false, trace };
		}

		const file = {
			path: this.#repoPath,
			commit: scope.commit,
			filePath: gitPathArgument(scope.path),
		};
		const lines = scope.lines;
		if (lines === undefined) {
			const page = await safeInvoke<WirePage>("file_history", {
				...file,
				skip,
			});
			return { changes: page.changes.map(fileChange), more: page.more };
		}

		const page = await safeInvoke<WireLinePage>("line_history", {
			...file,
			first: lines.first,
			last: lines.last,
			skip,
		});
		return { changes: page.changes.map(lineChange), more: page.more };
	}

	filesOf(commit: string): Promise<readonly FileDiff[]> {
		return safeInvoke<FileDiff[]>("list_commit_files", {
			path: this.#repoPath,
			oid: commit,
		});
	}

	filesAt(commit: string): Promise<readonly RevisionFile[]> {
		return safeInvoke<RevisionFile[]>("list_revision_files", {
			path: this.#repoPath,
			commit,
		});
	}

	async hunksBetween(
		base: string,
		file: FileAtCommit,
	): Promise<readonly DiffHunk[]> {
		const [diff] = await safeInvoke<FileDiff[]>("diff_compare_file", {
			path: this.#repoPath,
			baseOid: base,
			targetOid: file.commit,
			filePath: gitPathArgument(file.path),
			options: {
				contextLines: 0,
				ignoreWhitespace: false,
				showFullFile: false,
			},
		});

		return diff?.hunks ?? [];
	}
}

function fileChange(wire: WireChange): FileChange {
	return { ...changeIn(wire), lines: null };
}

function lineChange(wire: WireLineChange): FileChange {
	const lines = wire.ranges.flatMap((range) =>
		range.lines.map((line, at) => ({
			number: range.start + at,
			text: line.text,
			written: line.changed,
		})),
	);

	return { ...changeIn(wire), lines };
}

function changeIn(wire: WireChange): Omit<FileChange, "lines"> {
	return {
		commit: wire.commit,
		summary: wire.summary,
		authorName: wire.author_name,
		authorTime: wire.author_timestamp,
		path: pathKey(wire.path, wire.path_bytes),
		change: changeOf(wire),
	};
}

function changeOf(wire: WireChange): Change {
	switch (wire.kind) {
		case "renamed":
		case "copied":
			return {
				kind: wire.kind,
				oldPath: pathKey(wire.old_path, wire.old_path_bytes),
				edited: wire.edited,
			};
		default:
			return { kind: wire.kind };
	}
}

/** What `file_history` returns. */
interface WirePage {
	changes: WireChange[];
	more: boolean;
}

/** What `line_history` returns. */
interface WireLinePage {
	changes: WireLineChange[];
	more: boolean;
}

type WireLineChange = WireChange & {
	ranges: { start: number; lines: { text: string; changed: boolean }[] }[];
};

type WireChange = WireCommit &
	(
		| {
				kind: "added" | "edited" | "mode_changed" | "deleted" | "type_changed";
		  }
		| {
				kind: "renamed" | "copied";
				old_path: string;
				old_path_bytes?: number[];
				edited: boolean;
		  }
	);

interface WireCommit {
	commit: string;
	parents: string[];
	summary: string;
	author_name: string;
	author_email: string;
	author_timestamp: number;
	committer_name: string;
	committer_email: string;
	committer_timestamp: number;
	path: string;
	path_bytes?: number[];
}
