import type { TextRange } from "./character-history.js";
import { codeLine } from "./diff-utils.js";
import type { HistoryScope } from "./file-history.js";
import { fileKey, pathKey } from "./file-status.js";
import type { RevSpec } from "./rev-spec.js";
import type { DiffLine, FileDiff } from "./types.js";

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

/** The lines `selected` covers in the commit that holds them, whose line history
 *  reads back from there: the version after the change, or the one before it
 *  where the change removed every line selected. Null where that version is no
 *  commit, or no line selected has a number in it. */
export function lineHistoryOf(
	sides: DiffSides,
	file: FileDiff,
	selected: readonly DiffLine[],
): HistoryScope | null {
	const side = selected.some(
		(line) => line.origin === "Add" || line.origin === "Context",
	)
		? "new"
		: "old";
	const rev = side === "old" ? sides.before : sides.after;
	const numbers = selected
		.map((line) => (side === "old" ? line.old_lineno : line.new_lineno))
		.filter((number) => number !== null);
	if (rev.type !== "commit" || numbers.length === 0) return null;

	return {
		commit: rev.oid,
		path: keyOn(file, side),
		lines: { first: Math.min(...numbers), last: Math.max(...numbers) },
	};
}

/** The characters `range` covers of `line`, shown on `side`, in the commit that
 *  holds them, whose history reads back from there. Null where that version is
 *  no commit, or the line has no number in it. */
export function charactersHistoryOf(
	sides: DiffSides,
	file: FileDiff,
	line: DiffLine,
	side: LineSide,
	range: TextRange,
): HistoryScope | null {
	const rev = side === "old" ? sides.before : sides.after;
	const number = side === "old" ? line.old_lineno : line.new_lineno;
	if (rev.type !== "commit" || number === null) return null;

	return {
		commit: rev.oid,
		path: keyOn(file, side),
		characters: {
			line: number,
			text: codeLine(line),
			from: range.from,
			to: range.to,
		},
	};
}

function keyOn(file: FileDiff, side: LineSide): string {
	if (side === "old" && file.old_path !== null)
		return pathKey(file.old_path, file.old_path_bytes);

	return fileKey(file);
}
