import type { RevSpec } from "../command-arguments.js";
import type { DiffLine, FileDiff, FileStatus } from "../command-replies.js";
import type { DiffSides } from "./diff-sides.js";
import { type FileKey, fileKey, fileStatusOf, pathKey } from "./file-status.js";

export interface ShownFile {
	readonly side: Exclude<RevSpec, { readonly type: "empty" }>;
	readonly path: FileKey;
}

export interface LineSpan {
	readonly first: number;
	readonly last: number;
}

/** `shownId` is the version the view drew, so a file that changed since is
 *  refused rather than read. */
export interface ShownLines extends ShownFile {
	readonly lines: LineSpan;
	readonly shownId: string | null;
	readonly ignoreWhitespace: boolean;
}

export type LineSide = "old" | "new";

export interface LineNumbers {
	readonly oldLine: number | null;
	readonly newLine: number | null;
}

/** A removed line exists only before the change, and every other line is
 *  read after it. */
export function inlineSide(line: DiffLine): LineSide {
	return line.origin === "Delete" ? "old" : "new";
}

interface CreditedLine {
	readonly rev: Exclude<RevSpec, { readonly type: "empty" }>;
	readonly path: FileKey;
	readonly shownId: string | null;
	readonly line: number;
}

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

/** On the side after the change where any selected line is there, and
 *  otherwise before it, which then holds only lines the change removed. */
export function selectedLines(
	sides: DiffSides,
	file: FileDiff,
	selected: readonly DiffLine[],
	ignoreWhitespace: boolean,
): ShownLines | null {
	const after = numbersOn(selected, "new");
	const side = after.length > 0 ? "new" : "old";
	const numbers = after.length > 0 ? after : numbersOn(selected, "old");
	const rev = side === "old" ? sides.before : sides.after;
	if (numbers.length === 0 || rev.type === "empty") return null;

	return {
		side: rev,
		path: keyOn(file, side),
		lines: { first: Math.min(...numbers), last: Math.max(...numbers) },
		shownId: side === "old" ? file.old_id : file.new_id,
		ignoreWhitespace,
	};
}

function numbersOn(lines: readonly DiffLine[], side: LineSide): number[] {
	return lines.flatMap((line) => {
		const number = side === "old" ? line.old_lineno : line.new_lineno;
		return number === null ? [] : [number];
	});
}

type FilePaths = Pick<
	FileStatus,
	"path" | "path_bytes" | "old_path" | "old_path_bytes"
>;

export type ChangedFile = FilePaths & Pick<FileStatus, "status">;

export function changedFileOf(diff: FileDiff): ChangedFile {
	return { ...diff, status: fileStatusOf(diff.status) };
}

/** A commit names a file it deleted itself, so the history lists the
 *  deletion. Any other diff names a deleted file before the change, because
 *  the version after it may never have held the file, as a comparison's
 *  target never does when only the base's line added it. */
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

function keyOn(file: FilePaths, side: LineSide): FileKey {
	if (side === "old" && file.old_path !== null) {
		return pathKey(file.old_path, file.old_path_bytes);
	}

	return fileKey(file);
}

/** Both halves can show lines from one version, as a file shown whole shows
 *  the working tree's on either side, and that version is read once. */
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

	return Array.from(spans.values());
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

export function versionKey(rev: ShownLines["side"], path: FileKey): string {
	return JSON.stringify([rev, path]);
}
