import type { LineSpan } from "./file-history.js";
import { fileKey, pathKey } from "./file-status.js";
import type { RevSpec } from "./rev-spec.js";
import type { DiffLine, FileDiff } from "./types.js";

/** The file one side of a view shows, by its path key there. */
export interface ShownFile {
	readonly side: Exclude<RevSpec, { type: "empty" }>;
	readonly path: string;
}

/** A run of the lines one side of a view shows, with what the view drew them
 *  from: the id of the version drawn, where it knows it, so a file that changed
 *  since is refused rather than read, and whether its diffs ignore whitespace,
 *  which decides the lines an uncommitted change wrote. */
export interface ShownLines extends ShownFile {
	readonly lines: LineSpan;
	readonly shownId: string | null;
	readonly ignoreWhitespace: boolean;
}

/** The two versions of a file a diff sets side by side. */
export interface DiffSides {
	readonly before: RevSpec;
	readonly after: RevSpec;
}

/** The half of a diff a line is shown on: the version before or after it. */
export type LineSide = "old" | "new";

/** The half a line of the unified layout belongs to. A removed line exists only
 *  before the change, and every other line is read after it. */
export function inlineSide(line: DiffLine): LineSide {
	return line.origin === "Delete" ? "old" : "new";
}

/** One line of the file one side of a diff shows, as the credit reads it. */
export interface CreditedLine {
	/** The version that side shows. */
	readonly rev: Exclude<RevSpec, { type: "empty" }>;
	/** The file's path key on that side. */
	readonly path: string;
	/** The id of the version the diff drew on that side, where it knows it. */
	readonly shownId: string | null;
	readonly line: number;
}

/** `line` as `side` of `file` shows it, or null where that side shows no
 *  file or the line has no number there. */
export function creditedLine(
	sides: DiffSides,
	file: FileDiff,
	line: Pick<DiffLine, "old_lineno" | "new_lineno">,
	side: LineSide,
): CreditedLine | null {
	const rev = side === "old" ? sides.before : sides.after;
	const number = side === "old" ? line.old_lineno : line.new_lineno;
	if (rev.type === "empty" || number === null) return null;

	const shownId = side === "old" ? file.old_id : file.new_id;
	return { rev, path: keyOn(file, side), shownId, line: number };
}

/** Lines `lines` of the file `side` of a diff shows, or null where that side
 *  shows no file. */
export function shownLinesOf(
	sides: DiffSides,
	file: FileDiff,
	side: LineSide,
	lines: LineSpan,
	ignoreWhitespace: boolean,
): ShownLines | null {
	const rev = side === "old" ? sides.before : sides.after;
	if (rev.type === "empty") return null;

	const shownId = side === "old" ? file.old_id : file.new_id;
	const path = keyOn(file, side);
	return { side: rev, path, lines, shownId, ignoreWhitespace };
}

/** The lines `selected` covers, on the side after the change where any of
 *  them is there, and otherwise on the side before it, which holds only the
 *  lines the change removed. Null where no line selected is a line of the file. */
export function selectedLines(
	sides: DiffSides,
	file: FileDiff,
	selected: readonly DiffLine[],
	ignoreWhitespace: boolean,
): ShownLines | null {
	const after = numbersOn(selected, "new");
	const side = after.length > 0 ? "new" : "old";
	const numbers = after.length > 0 ? after : numbersOn(selected, "old");
	if (numbers.length === 0) return null;

	const lines = { first: Math.min(...numbers), last: Math.max(...numbers) };
	return shownLinesOf(sides, file, side, lines, ignoreWhitespace);
}

function numbersOn(lines: readonly DiffLine[], side: LineSide): number[] {
	return lines.flatMap((line) => {
		const number = side === "old" ? line.old_lineno : line.new_lineno;
		return number === null ? [] : [number];
	});
}

/** The file a diff shows: as the version after the change holds it, or as the
 *  version before held it where the change deleted it or nothing follows. */
export function shownFileOf(
	sides: DiffSides,
	file: FileDiff,
): ShownFile | null {
	const before = file.status === "Deleted" || sides.after.type === "empty";
	const side = before ? "old" : "new";
	const rev = before ? sides.before : sides.after;
	if (rev.type === "empty") return null;

	return { side: rev, path: keyOn(file, side) };
}

/** The path key `file` has on `side`. */
export function keyOn(file: FileDiff, side: LineSide): string {
	if (side === "old" && file.old_path !== null)
		return pathKey(file.old_path, file.old_path_bytes);

	return fileKey(file);
}
