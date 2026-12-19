import type { TextRange } from "./character-history.js";
import { codeLine } from "./diff-utils.js";
import type { HistoryScope } from "./file-history.js";
import { fileKey, pathKey } from "./file-status.js";
import type { RevSpec } from "./rev-spec.js";
import type { DiffHunk, DiffLine, FileDiff } from "./types.js";

/** The two versions of a file a diff sets side by side. */
export interface DiffSides {
	readonly before: RevSpec;
	readonly after: RevSpec;
}

/** The half of a diff a line is shown on: the version before or after it. */
export type LineSide = "old" | "new";

/** A version of a file blame reads: a commit, the one HEAD names, or the index. */
export type BlamedRev =
	| { readonly type: "commit"; readonly oid: string }
	| { readonly type: "head" }
	| { readonly type: "index" };

/** One line of one version of a file, which blame can name the last change of. */
export interface BlameTarget {
	readonly kind: "blame";
	readonly rev: BlamedRev;
	/** The path in that version, as bytes where git holds it as bytes. */
	readonly path: string | number[];
	readonly line: number;
}

/** A line only the working tree holds, whose change is neither committed nor
 *  staged, so no version git blames holds it. */
export interface UnstagedLine {
	readonly kind: "unstaged";
	readonly line: number;
}

/** Where the credit of a line comes from: git's blame of the version that holds
 *  it, or the working tree alone. */
export type CreditSource = BlameTarget | UnstagedLine;

/** Consecutive lines of one version of a file, `first` to `last`. */
export interface BlameSpan {
	readonly rev: BlamedRev;
	/** The path in that version, as bytes where git holds it as bytes. */
	readonly path: string | number[];
	readonly first: number;
	readonly last: number;
}

/** The half a line of the unified layout belongs to. A removed line exists only
 *  before the change, and every other line is read after it. */
export function inlineSide(line: DiffLine): LineSide {
	return line.origin === "Delete" ? "old" : "new";
}

/** Where the credit of `line`, shown on `side`, comes from, or null where
 *  that side holds no version to credit it in. */
export function creditSource(
	sides: DiffSides,
	file: FileDiff,
	line: DiffLine,
	side: LineSide,
): CreditSource | null {
	const rev = side === "old" ? sides.before : sides.after;
	const number = side === "old" ? line.old_lineno : line.new_lineno;
	if (number === null) return null;

	switch (rev.type) {
		case "commit":
		case "head":
		case "index":
			return { kind: "blame", rev, path: pathOn(file, side), line: number };
		case "workingTree":
			return inWorkingTree(sides, file, line, number);
		case "empty":
			return null;
	}
}

/** Beside the index, a line the working tree added is only there, and any other
 *  is the index's line. Beside the working tree itself nothing tells them apart. */
function inWorkingTree(
	sides: DiffSides,
	file: FileDiff,
	line: DiffLine,
	number: number,
): CreditSource | null {
	if (sides.before.type !== "index") return null;
	if (line.origin === "Add") return { kind: "unstaged", line: number };

	return creditSource(sides, file, line, "old");
}

function pathOn(file: FileDiff, side: LineSide): string | number[] {
	if (side === "old" && file.old_path !== null)
		return file.old_path_bytes ?? file.old_path;

	return file.path_bytes ?? file.path;
}

/** The commit HEAD names, and the change the index stages to the file a diff
 *  shows, which together place a line of the index or the working tree in
 *  that commit. */
export interface Head {
	readonly commit: string;
	/** What takes HEAD's version of the file to the index's, or null where the
	 *  index holds the file as HEAD does. */
	readonly staged: FileDiff | null;
}

/** One line of a file as a commit holds it. */
interface CommittedLine {
	readonly commit: string;
	readonly path: string;
	readonly line: number;
}

/** The lines `selected` covers in the commit that holds them, whose line history
 *  reads back from there: the version after the change, or the one before it
 *  where no commit holds any line selected after it. A line the index or the
 *  working tree holds unchanged reads from `head`. Null where no commit holds a
 *  line selected. */
export function lineHistoryOf(
	sides: DiffSides,
	file: FileDiff,
	selected: readonly DiffLine[],
	head?: Head,
): HistoryScope | null {
	const after = committedLinesOf(sides, file, selected, "new", head);
	const held =
		after.length > 0
			? after
			: committedLinesOf(sides, file, selected, "old", head);
	if (held.length === 0) return null;

	const numbers = held.map((line) => line.line);
	return {
		commit: held[0].commit,
		path: held[0].path,
		lines: { first: Math.min(...numbers), last: Math.max(...numbers) },
	};
}

/** The characters `range` covers of `line`, shown on `side`, in the commit that
 *  holds them, whose history reads back from there. A line the index or the
 *  working tree holds unchanged reads from `head`. Null where no commit holds
 *  the line. */
export function charactersHistoryOf(
	sides: DiffSides,
	file: FileDiff,
	line: DiffLine,
	side: LineSide,
	range: TextRange,
	head?: Head,
): HistoryScope | null {
	const held = committedLineOf(sides, file, line, side, head);
	if (held === null) return null;

	return {
		commit: held.commit,
		path: held.path,
		characters: {
			line: held.line,
			text: codeLine(line),
			from: range.from,
			to: range.to,
		},
	};
}

function committedLinesOf(
	sides: DiffSides,
	file: FileDiff,
	selected: readonly DiffLine[],
	side: LineSide,
	head: Head | undefined,
): CommittedLine[] {
	return selected.flatMap((line) => {
		const held = committedLineOf(sides, file, line, side, head);
		return held === null ? [] : [held];
	});
}

/** Where a commit holds `line`, shown on `side`. A line shown as the index or
 *  the working tree holds it reads where the side before holds it, and a line
 *  of the index reads where HEAD holds it. Null where only the index or the
 *  working tree holds it. */
function committedLineOf(
	sides: DiffSides,
	file: FileDiff,
	line: DiffLine,
	side: LineSide,
	head: Head | undefined,
): CommittedLine | null {
	const rev = side === "old" ? sides.before : sides.after;
	const number = side === "old" ? line.old_lineno : line.new_lineno;
	if (number === null) return null;

	switch (rev.type) {
		case "commit":
			return { commit: rev.oid, path: keyOn(file, side), line: number };
		case "head":
			return head === undefined
				? null
				: { commit: head.commit, path: keyOn(file, side), line: number };
		case "empty":
			return null;
	}

	if (side === "new") return committedLineOf(sides, file, line, "old", head);
	if (rev.type === "workingTree" || head === undefined) return null;

	return inHead(head, file, number);
}

/** Where HEAD holds `line` of the index's version of `file`, or null where the
 *  index added it. */
function inHead(
	head: Head,
	file: FileDiff,
	line: number,
): CommittedLine | null {
	if (head.staged === null)
		return { commit: head.commit, path: keyOn(file, "old"), line };

	const number = headLineOf(head.staged.hunks, line);
	return number === null
		? null
		: { commit: head.commit, path: keyOn(head.staged, "old"), line: number };
}

/** The line of HEAD's version that `line` of the index's version is, past the
 *  hunks that take the one to the other, or null where a hunk added it. */
function headLineOf(hunks: readonly DiffHunk[], line: number): number | null {
	let shift = 0;
	for (const hunk of hunks) {
		const held = hunk.lines.find((shown) => shown.new_lineno === line);
		if (held !== undefined)
			return held.origin === "Context" ? held.old_lineno : null;
		if (endsAbove(hunk, line)) shift += hunk.old_lines - hunk.new_lines;
	}

	return line + shift;
}

/** Whether `hunk` ends above `line` of the version after it. A hunk that only
 *  removes lines sits below the line its header names. */
function endsAbove(hunk: DiffHunk, line: number): boolean {
	const last =
		hunk.new_lines === 0 ? hunk.new_start : hunk.new_start + hunk.new_lines - 1;
	return last < line;
}

function keyOn(file: FileDiff, side: LineSide): string {
	if (side === "old" && file.old_path !== null)
		return pathKey(file.old_path, file.old_path_bytes);

	return fileKey(file);
}
