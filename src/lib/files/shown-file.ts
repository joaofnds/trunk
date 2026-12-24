import type { RevSpec } from "../command-arguments.js";
import type {
	DiffLine,
	DiffStatus,
	FileDiff,
	FileStatusType,
} from "../command-replies.js";
import type { DiffSides } from "./diff-sides.js";
import { type FileKey, fileKey, pathKey } from "./file-status.js";

/** The file one side of a view shows, by its path key there. */
export interface ShownFile {
	readonly side: Exclude<RevSpec, { type: "empty" }>;
	readonly path: FileKey;
}

/** A run of a file's lines, numbered from 1, the first and the last included. */
export interface LineSpan {
	readonly first: number;
	readonly last: number;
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

/** The half of a diff a line is shown on: the version before or after it. */
export type LineSide = "old" | "new";

/** The numbers a line has on each side of the change. */
export interface LineNumbers {
	readonly oldLine: number | null;
	readonly newLine: number | null;
}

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
	readonly path: FileKey;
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

/** A file as a diff or a file list names it: its path on each side, and how
 *  the change treated it. */
export type ChangedFile = Pick<
	FileDiff,
	"path" | "path_bytes" | "old_path" | "old_path_bytes"
> & { readonly status: DiffStatus | FileStatusType };

/** The file whose history a diff of `sides` leads to, or null where its version
 *  is not known. A commit names a file it deleted itself, so the history lists
 *  the deletion. Any other diff names a deleted file before the change, because
 *  the version after it may never have held the file, as a comparison's target
 *  never does when only the base's line added it. */
export function shownFileOf(
	sides: DiffSides,
	file: ChangedFile,
	{ ofCommit }: { ofCommit: boolean },
): ShownFile | null {
	const side = file.status === "Deleted" && !ofCommit ? "old" : "new";
	const rev = side === "old" ? sides.before : sides.after;
	if (rev.type === "empty") return null;

	return { side: rev, path: keyOn(file, side) };
}

/** The path key `file` has on `side`. */
function keyOn(file: ChangedFile, side: LineSide): FileKey {
	if (side === "old" && file.old_path !== null)
		return pathKey(file.old_path, file.old_path_bytes);

	return fileKey(file);
}

/** For each version of the file that `file` shows lines from, the lines it
 *  shows, lowest to highest. Both halves can show lines from one version, as
 *  a file shown whole shows the working tree's on either side, and that
 *  version is read once. */
export function shownSpans(
	sides: DiffSides,
	file: FileDiff,
	ignoreWhitespace: boolean,
): ShownLines[] {
	const lines = file.hunks.flatMap((hunk) => hunk.lines);
	const spans = new Map<string, ShownLines>();

	for (const side of ["old", "new"] as const) {
		for (const line of lines) {
			const credited = creditedLine(sides, file, line, side);
			if (credited === null) continue;

			const key = versionKey(credited.rev, credited.path);
			const span = spans.get(key) ?? spanAt(credited, ignoreWhitespace);
			spans.set(key, {
				...span,
				lines: {
					first: Math.min(span.lines.first, credited.line),
					last: Math.max(span.lines.last, credited.line),
				},
			});
		}
	}

	return [...spans.values()];
}

function spanAt(credited: CreditedLine, ignoreWhitespace: boolean): ShownLines {
	return {
		side: credited.rev,
		path: credited.path,
		lines: { first: credited.line, last: credited.line },
		shownId: credited.shownId,
		ignoreWhitespace,
	};
}

/** The key of the version of the file at `path` that `rev` holds. */
export function versionKey(rev: ShownLines["side"], path: FileKey): string {
	return JSON.stringify([rev, path]);
}
