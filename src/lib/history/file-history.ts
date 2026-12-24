import type {
	DiffHunk,
	FileDiff,
	OriginRefusal,
	UncommittedChangeKind,
	FileChange as WireChange,
	LineChange as WireLineChange,
} from "../command-replies.js";
import {
	displayPath,
	type FileKey,
	gitPathArgument,
	pathKey,
} from "../files/file-status.js";
import type { LineSpan, ShownFile, ShownLines } from "../files/shown-file.js";
import { safeInvoke } from "../invoke.js";

export interface FileAtCommit {
	readonly commit: string;
	readonly path: FileKey;
}

export interface HistoryScope extends FileAtCommit {
	readonly lines?: LineSpan;
}

interface FollowedLine {
	readonly number: number;
	readonly text: string;
	readonly written: boolean;
}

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
			readonly oldPath: FileKey;
			readonly edited: boolean;
	  };

const EVENTS = {
	added: "Added",
	edited: null,
	mode_changed: "Mode changed",
	deleted: "Deleted",
	type_changed: "Type changed",
} as const;

export function changeEvent(change: Change): string | null {
	if (change.kind !== "renamed" && change.kind !== "copied") {
		return EVENTS[change.kind];
	}

	const moved = change.kind === "renamed" ? "Renamed" : "Copied";
	const event = `${moved} from ${displayPath(change.oldPath)}`;
	return change.edited ? `${event}, and edited` : event;
}

export interface FileChange {
	readonly commit: string;
	readonly summary: string;
	readonly authorName: string;
	readonly authorTime: number;
	readonly path: FileKey;
	readonly change: Change;
	/** None where a merge changed these lines while joining its parents, and
	 *  null in the history of the whole file. */
	readonly lines: readonly FollowedLine[] | null;
}

export interface PressStep {
	readonly change: UncommittedChangeKind;
}

/** Null where only the place between two lines reached this start. */
export interface PressStart extends FileAtCommit {
	readonly lines: LineSpan | null;
}

/** Null where the side shown is no commit's, and the newest change below a
 *  commit that left the file alone. */
export interface FileStart extends FileAtCommit {
	readonly change: string | null;
}

export type Pressed =
	| {
			readonly status: "pressed";
			readonly steps: readonly PressStep[];
			readonly starts: readonly PressStart[];
	  }
	| { readonly status: "refused"; readonly reason: OriginRefusal };

export interface FileHistoryPage {
	readonly changes: readonly FileChange[];
	readonly more: boolean;
}

export interface FileHistories {
	pageOf(scope: HistoryScope, skip: number): Promise<FileHistoryPage>;
	filesOf(commit: string): Promise<readonly FileDiff[]>;
	hunksBetween(base: string, file: FileAtCommit): Promise<readonly DiffHunk[]>;
	press(shown: ShownLines): Promise<Pressed>;
	fileStarts(shown: ShownFile): Promise<readonly FileStart[]>;
}

export class GitFileHistories implements FileHistories {
	readonly #repoPath: string;

	constructor(repoPath: string) {
		this.#repoPath = repoPath;
	}

	async pageOf(scope: HistoryScope, skip: number): Promise<FileHistoryPage> {
		const file = {
			path: this.#repoPath,
			commit: scope.commit,
			filePath: gitPathArgument(scope.path),
		};
		const lines = scope.lines;
		if (lines === undefined) {
			const page = await safeInvoke("file_history", {
				...file,
				skip,
			});
			return { changes: page.changes.map(fileChange), more: page.more };
		}

		const page = await safeInvoke("line_history", {
			...file,
			lines,
			skip,
		});
		return { changes: page.changes.map(lineChange), more: page.more };
	}

	filesOf(commit: string): Promise<readonly FileDiff[]> {
		return safeInvoke("list_commit_files", {
			path: this.#repoPath,
			oid: commit,
		});
	}

	async hunksBetween(
		base: string,
		file: FileAtCommit,
	): Promise<readonly DiffHunk[]> {
		const files = await safeInvoke("diff_compare_file", {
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

		return files.at(0)?.hunks ?? [];
	}

	async press(shown: ShownLines): Promise<Pressed> {
		const pressed = await safeInvoke("history_press", {
			path: this.#repoPath,
			side: shown.side,
			filePath: gitPathArgument(shown.path),
			first: shown.lines.first,
			last: shown.lines.last,
			ignoreWhitespace: shown.ignoreWhitespace,
			shownId: shown.shownId,
		});
		if (pressed.status === "refused") return pressed;

		return {
			status: "pressed",
			steps: pressed.steps,
			starts: pressed.starts.map((start) => ({
				...start,
				path: pathKey(start.path),
			})),
		};
	}

	async fileStarts(shown: ShownFile): Promise<readonly FileStart[]> {
		const starts = await safeInvoke("file_history_starts", {
			path: this.#repoPath,
			side: shown.side,
			filePath: gitPathArgument(shown.path),
		});

		return starts.map((start) => ({
			commit: start.commit,
			path: pathKey(start.path, start.path_bytes),
			change: start.change,
		}));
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
