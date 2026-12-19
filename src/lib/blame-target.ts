import type { RevSpec } from "./rev-spec.js";
import type { DiffLine, FileDiff } from "./types.js";

/** The two versions of a file a diff sets side by side. */
export interface DiffSides {
	readonly before: RevSpec;
	readonly after: RevSpec;
}

/** The half of a diff a line is shown on: the version before or after it. */
export type LineSide = "old" | "new";

/** One line of a file as one commit holds it, which blame can name the author of. */
export interface BlameTarget {
	readonly commit: string;
	/** The path in that commit, as bytes where git holds it as bytes. */
	readonly path: string | number[];
	readonly line: number;
}

/** Consecutive lines of a file as one commit holds it, `first` to `last`. */
export interface BlameSpan {
	readonly commit: string;
	/** The path in that commit, as bytes where git holds it as bytes. */
	readonly path: string | number[];
	readonly first: number;
	readonly last: number;
}

/** The half a line of the unified layout belongs to. A removed line exists only
 *  before the change, and every other line is read after it. */
export function inlineSide(line: DiffLine): LineSide {
	return line.origin === "Delete" ? "old" : "new";
}

/** The commit, path and line whose author `line` is credited to, when it is
 *  shown on `side`, or null where that side holds no commit. */
export function blameTarget(
	sides: DiffSides,
	file: FileDiff,
	line: DiffLine,
	side: LineSide,
): BlameTarget | null {
	const rev = side === "old" ? sides.before : sides.after;
	const number = side === "old" ? line.old_lineno : line.new_lineno;
	if (rev.type !== "commit" || number === null) return null;

	return { commit: rev.oid, path: pathOn(file, side), line: number };
}

function pathOn(file: FileDiff, side: LineSide): string | number[] {
	if (side === "old" && file.old_path !== null)
		return file.old_path_bytes ?? file.old_path;

	return file.path_bytes ?? file.path;
}
