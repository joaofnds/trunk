import { displayPath, gitPathArgument, pathKey } from "./file-status.js";
import { safeInvoke } from "./invoke.js";
import type { DiffHunk, FileDiff, RevisionFile } from "./types.js";

/** A file as one commit holds it. */
export interface FileAtCommit {
	readonly commit: string;
	/** The file's path key in that commit. */
	readonly path: string;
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
	readonly authorEmail: string;
	/** The author date, in seconds since the epoch. */
	readonly authorTime: number;
	readonly path: string;
	readonly change: Change;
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
}

/** Where a file's history is read, and the files each commit in it changed. */
export interface FileHistories {
	/** The file's changes from its commit back, after the `skip` newest. */
	pageOf(file: FileAtCommit, skip: number): Promise<FileHistoryPage>;
	/** The files `commit` changed against its first parent, with no content read. */
	filesOf(commit: string): Promise<readonly FileDiff[]>;
	/** Every file the tree of `commit` holds, sorted by path. */
	filesAt(commit: string): Promise<readonly RevisionFile[]>;
	/** The hunks that take the file from how `base` held it, under its path there,
	 *  to `file`, read with no context lines. None where its text reads the same. */
	hunksBetween(base: string, file: FileAtCommit): Promise<readonly DiffHunk[]>;
}

/** File histories as the user's own git follows them in the repository at `repoPath`. */
export class GitFileHistories implements FileHistories {
	readonly #repoPath: string;

	constructor(repoPath: string) {
		this.#repoPath = repoPath;
	}

	async pageOf(file: FileAtCommit, skip: number): Promise<FileHistoryPage> {
		const page = await safeInvoke<WirePage>("file_history", {
			path: this.#repoPath,
			commit: file.commit,
			filePath: gitPathArgument(file.path),
			skip,
		});

		return { changes: page.changes.map(fileChange), more: page.more };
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
	return {
		commit: wire.commit,
		summary: wire.summary,
		authorName: wire.author_name,
		authorEmail: wire.author_email,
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
