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
	/** Whether the version after is local work a commit keeps, as a stash or a
	 *  review's snapshot does, which no history holds. Its lines read where the
	 *  version before holds them, and a line it added reads nowhere. */
	readonly afterIsLocalWork: boolean;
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
	layers: Layers = {},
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
			return inWorkingTree(sides, file, line, number, layers);
		case "empty":
			return null;
	}
}

/** Beside the index, a line the working tree added is only there, and any other
 *  is the index's line. In a file shown whole, what the working tree changes
 *  tells them apart, and nothing does until it is read. */
function inWorkingTree(
	sides: DiffSides,
	file: FileDiff,
	line: DiffLine,
	number: number,
	layers: Layers,
): CreditSource | null {
	switch (sides.before.type) {
		case "index":
			if (line.origin === "Add") return { kind: "unstaged", line: number };
			return creditSource(sides, file, line, "old", layers);
		case "workingTree":
			return inShownWhole(file, number, layers);
		default:
			return null;
	}
}

function inShownWhole(
	file: FileDiff,
	number: number,
	{ unstaged }: Layers,
): CreditSource | null {
	if (unstaged === undefined) return null;

	const held = inIndex(unstaged, number);
	if (held === null) return { kind: "unstaged", line: number };

	return {
		kind: "blame",
		rev: { type: "index" },
		path: pathOn(file, "new"),
		line: held,
	};
}

/** The line of the index's version of a file that `line` of the working
 *  tree's is, where `unstaged` takes the one to the other, or null where the
 *  working tree added it. */
function inIndex(unstaged: FileDiff | null, line: number): number | null {
	return unstaged === null ? line : lineBefore(unstaged.hunks, line);
}

function pathOn(file: FileDiff, side: LineSide): string | number[] {
	if (side === "old" && file.old_path !== null)
		return file.old_path_bytes ?? file.old_path;

	return file.path_bytes ?? file.path;
}

/** The commit HEAD names, and what the index and the working tree change in
 *  the file a diff shows, which together place a line of either in that commit.
 *  A part not read yet is absent, and places no line. */
export interface Layers {
	readonly head?: string;
	/** What takes HEAD's version of the file to the index's, or null where the
	 *  index holds the file as HEAD does. */
	readonly staged?: FileDiff | null;
	/** What takes the index's version of the file to the working tree's, or
	 *  null where the working tree holds the file as the index does. */
	readonly unstaged?: FileDiff | null;
}

/** Why no commit's history reads lines: no commit holds them yet, or a part
 *  of what places them in one is not read yet. */
export type NoHistory = "uncommitted" | "unread";

/** A line of a diff by its numbers on each side, null on a side without it. */
type NumberedLine = Pick<DiffLine, "old_lineno" | "new_lineno">;

/** One line of a file as a commit holds it. */
interface CommittedLine {
	readonly commit: string;
	readonly path: string;
	readonly line: number;
}

/** The lines `selected` covers in the commit that holds them, whose line history
 *  reads back from there: the version after the change, or the one before it
 *  where no commit holds any line selected after it. A line the index or the
 *  working tree holds unchanged reads from HEAD, where `layers` place it. */
export function lineHistoryOf(
	sides: DiffSides,
	file: FileDiff,
	selected: readonly DiffLine[],
	layers: Layers = {},
): HistoryScope | NoHistory {
	const after = placedLinesOf(sides, file, selected, "new", layers);
	if (after.some(isHeld)) return historyOfLines(after);

	return historyOfLines(placedLinesOf(sides, file, selected, "old", layers));
}

/** Lines `first` to `last` of `side` of `file`, such as a block of a rendered
 *  document spans, in the commit that holds them, whose line history reads
 *  back from there. The diff need not show them. A line the index or the
 *  working tree holds unchanged reads from HEAD, where `layers` place it. */
export function spanHistoryOf(
	sides: DiffSides,
	file: FileDiff,
	side: LineSide,
	span: { readonly first: number; readonly last: number },
	layers: Layers = {},
): HistoryScope | NoHistory {
	const lines: NumberedLine[] = [];
	for (let number = span.first; number <= span.last; number++)
		lines.push(numberedOn(file, side, number));

	return historyOfLines(placedLinesOf(sides, file, lines, side, layers));
}

/** The span of the lines `placed` puts in a commit, or why none is: a line
 *  not placed yet waits on what is not read, before any is called uncommitted. */
function historyOfLines(
	placed: readonly (CommittedLine | NoHistory)[],
): HistoryScope | NoHistory {
	const held = placed.filter(isHeld);
	if (held.length === 0)
		return placed.includes("unread") ? "unread" : "uncommitted";

	const numbers = held.map((line) => line.line);
	return {
		commit: held[0].commit,
		path: held[0].path,
		lines: { first: Math.min(...numbers), last: Math.max(...numbers) },
	};
}

/** Line `number` of `side` of `file`, numbered on the side before it where it
 *  holds there too, as a diff of the whole file would show it. */
function numberedOn(
	file: FileDiff,
	side: LineSide,
	number: number,
): NumberedLine {
	if (side === "old") return { old_lineno: number, new_lineno: null };

	return { old_lineno: lineBefore(file.hunks, number), new_lineno: number };
}

/** The characters `range` covers of `line`, shown on `side`, in the commit that
 *  holds them, whose history reads back from there. A line the index or the
 *  working tree holds unchanged reads from HEAD, where `layers` place it. */
export function charactersHistoryOf(
	sides: DiffSides,
	file: FileDiff,
	line: DiffLine,
	side: LineSide,
	range: TextRange,
	layers: Layers = {},
): HistoryScope | NoHistory {
	const held = committedLineOf(sides, file, line, side, layers);
	if (!isHeld(held)) return held;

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

function placedLinesOf(
	sides: DiffSides,
	file: FileDiff,
	selected: readonly NumberedLine[],
	side: LineSide,
	layers: Layers,
): (CommittedLine | NoHistory)[] {
	return selected.map((line) =>
		committedLineOf(sides, file, line, side, layers),
	);
}

function isHeld(placed: CommittedLine | NoHistory): placed is CommittedLine {
	return typeof placed !== "string";
}

/** Where a commit holds `line`, shown on `side`. A line shown as the index,
 *  the working tree or local work a commit keeps holds it reads where the side
 *  before holds it, a line of a file shown whole reads where the index holds
 *  it, and a line of the index reads where HEAD holds it. Uncommitted where
 *  only the index, the working tree or that local work holds it, or `side`
 *  does not, and unread until the `layers` that place it are read. */
function committedLineOf(
	sides: DiffSides,
	file: FileDiff,
	line: NumberedLine,
	side: LineSide,
	layers: Layers,
): CommittedLine | NoHistory {
	const rev = side === "old" ? sides.before : sides.after;
	const number = side === "old" ? line.old_lineno : line.new_lineno;
	if (number === null) return "uncommitted";

	switch (rev.type) {
		case "commit":
			if (side === "new" && sides.afterIsLocalWork) break;
			return { commit: rev.oid, path: keyOn(file, side), line: number };
		case "head":
			return layers.head === undefined
				? "unread"
				: { commit: layers.head, path: keyOn(file, side), line: number };
		case "empty":
			return "uncommitted";
	}

	if (side === "new") return committedLineOf(sides, file, line, "old", layers);
	if (rev.type === "index") return inHead(layers, file, number);
	if (layers.unstaged === undefined) return "unread";

	const held = inIndex(layers.unstaged, number);
	return held === null ? "uncommitted" : inHead(layers, file, held);
}

/** Where HEAD holds `line` of the index's version of `file`. */
function inHead(
	layers: Layers,
	file: FileDiff,
	line: number,
): CommittedLine | NoHistory {
	const { head, staged } = layers;
	if (head === undefined || staged === undefined) return "unread";
	if (staged === null) return { commit: head, path: keyOn(file, "old"), line };

	const number = lineBefore(staged.hunks, line);
	return number === null
		? "uncommitted"
		: { commit: head, path: keyOn(staged, "old"), line: number };
}

/** The line of the version before `hunks` that `line` of the version after
 *  them is, or null where a hunk added it. */
function lineBefore(hunks: readonly DiffHunk[], line: number): number | null {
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
