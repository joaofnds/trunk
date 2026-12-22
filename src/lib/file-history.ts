import {
	type CharacterHistory,
	type ChosenReading,
	changesOf,
	type PressedText,
	tracePressed,
} from "./character-history.js";
import { displayPath, gitPathArgument, pathKey } from "./file-status.js";
import { safeInvoke } from "./invoke.js";
import {
	type BlameOptions,
	GitLineAuthors,
	type Refusal,
	type UncommittedChangeKind,
} from "./line-author.js";
import type { ShownFile, ShownLines } from "./shown-file.js";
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

/** What a history lists the changes to: a file from one commit back, or
 *  characters a reader pressed on a line a view drew. */
export type HistoryScope = FileScope | CharacterScope;

/** A file as one commit holds it, from that commit back, and only the changes
 *  to the block of its `lines`, where it names them. */
export type FileScope = FileAtCommit & {
	readonly lines?: LineSpan;
	/** The branch whose tip the commit is, where the history is one a press
	 *  reached and one branch ends there, which names a side of a merge. */
	readonly branch?: string;
	readonly pressed?: undefined;
	readonly chosen?: undefined;
};

/** Characters `pressed` on a line of the file at `path` as a view drew it,
 *  traced along the press's trail to the commits, following the readings
 *  `chosen` for the possible matches their trace meets. No one commit holds
 *  it, since each character reaches its own. */
export interface CharacterScope {
	readonly path: string;
	readonly pressed: PressedText;
	readonly chosen?: readonly ChosenReading[];
	readonly commit?: undefined;
	readonly lines?: undefined;
}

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

/** What an uncommitted change did where a press passed it: the lines it took
 *  out and put in, numbered from 1 in the versions below and above it. */
export interface StepHunk {
	readonly oldStart: number;
	readonly oldLines: number;
	readonly newStart: number;
	readonly newLines: number;
	/** The lines taken out, at most a cap of them where it took more. */
	readonly removed: readonly string[];
	/** The lines put in, capped as the removed ones are. */
	readonly added: readonly string[];
}

/** One uncommitted change a press passed through on its way to the commits:
 *  its hunks there, the first of them where it made more than a cap, which
 *  `hunkCount` counts in full. */
export interface PressStep {
	readonly change: UncommittedChangeKind;
	/** Whether the staging panel leaves the change out, as it leaves out an
	 *  edit to a file git skips and the text of a file git ignores. */
	readonly unlisted: boolean;
	readonly hunks: readonly StepHunk[];
	readonly hunkCount: number;
}

/** A commit's file a press reached below every uncommitted change, with the
 *  block of its lines the pressed ones came from, from the first to the last,
 *  or null where only the place between two lines reached it. */
export interface PressStart extends FileAtCommit {
	readonly lines: LineSpan | null;
	/** The branch whose tip the commit is, or null where no one branch ends
	 *  there. */
	readonly branch: string | null;
}

/** Where pressed lines came from: the uncommitted changes that wrote or
 *  replaced them, newest first, and the commits below those, or why no line of
 *  the file can be followed. */
export type Pressed =
	| {
			readonly status: "pressed";
			readonly steps: readonly PressStep[];
			readonly starts: readonly PressStart[];
	  }
	| { readonly status: "refused"; readonly reason: Refusal };

/** The way a line a view drew took through the changes not committed yet to a
 *  history start: each version it passed, its lines there, and the hunks that
 *  wrote them, each held once and named by its place. */
export interface Trail {
	/** In the order the press passed them. */
	readonly versions: readonly TrailVersion[];
	/** The pressed line first. */
	readonly lines: readonly TrailLine[];
	readonly hunks: readonly TrailHunk[];
	/** The pressed line as Git's checkout wrote it on disk, where the view drew
	 *  that form and not the one Git stores. */
	readonly checkout: string | null;
	/** The uncommitted changes that wrote the pressed line which the staging
	 *  panel leaves out, as it leaves out an edit to a file git skips. */
	readonly unlisted: readonly UncommittedChangeKind[];
}

/** A version the trail passed: one an uncommitted change made, or a history
 *  start, where the commits take over. */
export type TrailVersion =
	| { readonly kind: "change"; readonly change: UncommittedChangeKind }
	| { readonly kind: "start"; readonly commit: string; readonly path: string };

/** A line of a version of the trail, with what the change that made the version
 *  did to it, or no fate where the change wrote it beside a line the trail
 *  follows, which the trail quotes without following. */
export interface TrailLine {
	/** The version's place in the trail. */
	readonly version: number;
	readonly line: number;
	/** Null where the line is too long for the trail to send. */
	readonly text: string | null;
	readonly fate: TrailFate | null;
}

/** What the change that made a line's version did to it: nothing, as the line
 *  stands at a history start; kept it, as the line at `below`, whose text
 *  differs where the diffs ignore whitespace; wrote it, replacing a hunk of each
 *  version below, none where nothing is below; or nothing the trail can say,
 *  as comparing the line with what stood below is too large. */
export type TrailFate =
	| { readonly kind: "at_start" }
	| { readonly kind: "kept"; readonly below: number }
	| { readonly kind: "replaced"; readonly by: readonly TrailReplaced[] }
	| { readonly kind: "too_large" };

/** A hunk that wrote a line, by its place in the trail, and where among the
 *  hunk's added lines the line sits. */
export interface TrailReplaced {
	readonly hunk: number;
	readonly at: number;
}

/** The hunk of one version below that a change replaced to write lines: the
 *  version, by its place, and the lines removed from it and written, by their
 *  places in the trail. */
export interface TrailHunk {
	readonly below: number;
	readonly removed: readonly number[];
	readonly added: readonly number[];
}

/** Where a line a view drew came from, with the trail it took, or why no line of
 *  the file can be followed. */
export type PressedCharacters =
	| {
			readonly status: "pressed";
			readonly starts: readonly PressStart[];
			readonly trail: Trail;
	  }
	| { readonly status: "refused"; readonly reason: Refusal };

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
	/** Where `shown` came from, through the uncommitted changes to the commits. */
	press(shown: ShownLines): Promise<Pressed>;
	/** Where the one line `shown` names came from, as the view drew it, and the
	 *  trail it took. */
	pressCharacters(shown: ShownLines, drawn: string): Promise<PressedCharacters>;
	/** The commits and paths the history of the file `shown` names starts from,
	 *  none where nothing below it was ever committed. */
	fileStarts(shown: ShownFile): Promise<readonly FileScope[]>;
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
		if (scope.pressed !== undefined) {
			const trace = await tracePressed(
				scope.pressed,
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
			lines,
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

	async press(shown: ShownLines): Promise<Pressed> {
		const pressed = await this.#press(shown, null);
		if (pressed.status === "refused") return pressed;

		return {
			status: "pressed",
			steps: pressed.steps.map(pressStep),
			starts: pressed.starts,
		};
	}

	async pressCharacters(
		shown: ShownLines,
		drawn: string,
	): Promise<PressedCharacters> {
		const pressed = await this.#press(shown, drawn);
		if (pressed.status === "refused") return pressed;
		if (pressed.trail === undefined)
			throw new Error("The press answered drawn text with no trail");

		return {
			status: "pressed",
			starts: pressed.starts,
			trail: pressed.trail,
		};
	}

	#press(shown: ShownLines, drawn: string | null): Promise<WirePressed> {
		return safeInvoke<WirePressed>("history_press", {
			path: this.#repoPath,
			side: shown.side,
			filePath: gitPathArgument(shown.path),
			first: shown.lines.first,
			last: shown.lines.last,
			ignoreWhitespace: shown.ignoreWhitespace,
			shownId: shown.shownId,
			drawn,
		});
	}

	async fileStarts(shown: ShownFile): Promise<readonly FileScope[]> {
		const starts = await safeInvoke<WireFileStart[]>("file_history_starts", {
			path: this.#repoPath,
			side: shown.side,
			filePath: gitPathArgument(shown.path),
		});

		return starts.map((start) =>
			named(
				{ commit: start.commit, path: pathKey(start.path, start.path_bytes) },
				start.branch,
			),
		);
	}
}

/** `file` with the branch whose tip it is, where one is. */
export function named(file: FileAtCommit, branch: string | null): FileScope {
	return branch === null ? file : { ...file, branch };
}

function pressStep(wire: WirePressStep): PressStep {
	return {
		change: wire.change,
		unlisted: wire.unlisted,
		hunkCount: wire.hunk_count,
		hunks: wire.hunks.map((hunk) => ({
			oldStart: hunk.old_start,
			oldLines: hunk.old_lines,
			newStart: hunk.new_start,
			newLines: hunk.new_lines,
			removed: hunk.removed,
			added: hunk.added,
		})),
	};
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

/** What `history_press` returns, with a trail where it was given drawn text. A
 *  start's path is the text the line origin walked, which holds no path git
 *  keeps as bytes, and so is a trail's. */
type WirePressed =
	| {
			status: "pressed";
			steps: WirePressStep[];
			starts: PressStart[];
			trail?: Trail;
	  }
	| { status: "refused"; reason: Refusal };

interface WirePressStep {
	change: UncommittedChangeKind;
	unlisted: boolean;
	hunk_count: number;
	hunks: {
		old_start: number;
		old_lines: number;
		new_start: number;
		new_lines: number;
		removed: string[];
		added: string[];
	}[];
}

/** What `file_history_starts` returns for each start. */
interface WireFileStart {
	commit: string;
	path: string;
	path_bytes?: number[];
	branch: string | null;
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
