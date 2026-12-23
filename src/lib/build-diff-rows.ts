import { binarySummary } from "./binary-file.js";
import type {
	DiffHunk,
	DiffLine,
	FileDiff,
	Thread,
} from "./command-replies.js";
import {
	type FileThreads,
	indexFileThreads,
	threadsByFile,
} from "./comment-matching.js";
import {
	type ComposerPlace,
	composerOpensAbove,
	composerSitsUnder,
} from "./composer-place.js";
import type {
	DiffRow,
	DiffRowModel,
	HunkNavEntry,
	LineNumbers,
} from "./diff-rows.js";
import { pairLines } from "./diff-utils.js";
import { displayColumns } from "./display-columns.js";
import { MARKER_CHARS, markerFor } from "./line-marker.js";
import type { ContentMode, ReviewFilter } from "./types.js";

export interface BuildOptions {
	readonly content: ContentMode;
	readonly comments: Thread[];
	readonly reviewFilter: ReviewFilter;
	readonly collapsed: ReadonlySet<string>;
	/** Whether the view shows a per-file header bar, as the multi-file views do. */
	readonly fileHeaders: boolean;
	readonly tabSize: number;
	readonly invisibles: boolean;
	readonly composer: ComposerPlace | null;
}

/** One row per line. */
export function buildInlineRows(
	files: readonly FileDiff[],
	options: BuildOptions,
): DiffRowModel {
	return buildRows(files, options, { columnCount: 1, drawHunk: drawLines });
}

/** One row per pair of lines, the old side's beside the new side's. */
export function buildSplitRows(
	files: readonly FileDiff[],
	options: BuildOptions,
): DiffRowModel {
	return buildRows(files, options, { columnCount: 2, drawHunk: drawPairs });
}

export function countLines(files: readonly FileDiff[]): number {
	return files.reduce(
		(total, { hunks }) =>
			hunks.reduce((sum, { lines }) => sum + lines.length, total),
		0,
	);
}

/** What the layouts do differently: how many columns of code they draw, and
 *  the rows they make of a hunk's lines. */
interface CodeLayout {
	readonly columnCount: number;
	drawHunk(hunk: DiffHunk, at: HunkSpot): void;
}

/** Where a hunk's rows go, and what is drawn among them. */
interface HunkSpot {
	readonly rows: DiffRow[];
	/** The widest content drawn so far in each column. */
	readonly widest: number[];
	readonly path: string;
	readonly hunkIndex: number;
	/** How many of the file's lines come before the hunk. */
	readonly linesBefore: number;
	readonly threads: FileThreads;
	readonly options: BuildOptions;
}

function buildRows(
	files: readonly FileDiff[],
	options: BuildOptions,
	{ columnCount, drawHunk }: CodeLayout,
): DiffRowModel {
	const rows: DiffRow[] = [];
	const hunkNav: HunkNavEntry[] = [];
	const widest = new Array<number>(columnCount).fill(0);
	const comments = threadsByFile(options.comments, options.reviewFilter);

	for (const file of files) {
		const { path, hunks } = file;
		const collapsed = options.collapsed.has(path);

		if (options.fileHeaders) {
			rows.push({
				kind: "file-header",
				path,
				oldPath: file.old_path,
				collapsed,
			});
		}
		if (collapsed) continue;

		if (file.is_binary) {
			rows.push({ kind: "binary", path, text: binarySummary(file) });
			continue;
		}

		const threads = indexFileThreads(comments.get(path) ?? [], hunks);
		rows.push(...rowsAboveFile(file, threads.wholeFile, options.composer));

		let linesBefore = 0;
		for (const [hunkIndex, hunk] of hunks.entries()) {
			rows.push(...gapRows(path, hunkIndex, threads.gaps));
			hunkNav.push({ path, hunkIndex, rowIndex: rows.length });

			if (options.content === "hunk") {
				const { header } = hunk;
				rows.push({ kind: "hunk-header", path, hunkIndex, header });
			}

			drawHunk(hunk, {
				rows,
				widest,
				path,
				hunkIndex,
				linesBefore,
				threads,
				options,
			});
			linesBefore += hunk.lines.length;
		}

		rows.push(...gapRows(path, hunks.length, threads.gaps));
	}

	return {
		rows,
		hunkNav,
		gutterChars: String(largestLineNumber(files, options)).length + 1,
		markerChars: MARKER_CHARS,
		columns: widest,
		rangeEdges: new Map(),
		rangeAttachments: new Map(),
	};
}

function drawLines(hunk: DiffHunk, at: HunkSpot): void {
	const { rows, widest, path, hunkIndex, linesBefore, threads } = at;

	for (const [lineIndex, line] of hunk.lines.entries()) {
		const columns = columnsOf(line, at.options);
		widest[0] = Math.max(widest[0], columns);

		const numbers = { oldLine: line.old_lineno, newLine: line.new_lineno };
		rows.push({
			kind: "line",
			path,
			hunkIndex,
			lineIndex,
			flatIndex: linesBefore + lineIndex,
			line,
			columns,
			marker: markerFor(threads.starts.across(numbers)),
		});
		drawUnderLine(at, lineIndex, numbers);
	}
}

function drawPairs(hunk: DiffHunk, at: HunkSpot): void {
	const { rows, widest, path, hunkIndex, threads } = at;

	for (const row of pairLines(hunk.lines)) {
		const { left, right } = row;
		// The new side is the one the gutter arms a selection from, so it anchors
		// what hangs under the pair wherever it has a line.
		const anchor = right ?? left;
		if (!anchor) continue;

		const leftColumns = left ? columnsOf(left.line, at.options) : 0;
		const rightColumns = right ? columnsOf(right.line, at.options) : 0;
		widest[0] = Math.max(widest[0], leftColumns);
		widest[1] = Math.max(widest[1], rightColumns);

		const oldLine = left?.line.old_lineno ?? null;
		const newLine = right?.line.new_lineno ?? null;
		rows.push({
			kind: "pair",
			path,
			hunkIndex,
			row,
			leftColumns,
			rightColumns,
			markerLeft: markerFor(threads.starts.on("Old", oldLine)),
			markerRight: markerFor(threads.starts.on("New", newLine)),
		});
		drawUnderLine(at, anchor.lineIndex, { oldLine, newLine });
	}
}

/** What hangs under a line just drawn: the threads that end on it, then a
 *  composer for a new one. */
function drawUnderLine(
	{ rows, path, hunkIndex, linesBefore, threads, options }: HunkSpot,
	lineIndex: number,
	numbers: LineNumbers,
): void {
	const ending = threads.ends.across(numbers);
	if (ending.length > 0) {
		rows.push({
			kind: "comment",
			key: commentKey("line", path, hunkIndex, lineIndex),
			path,
			hunkIndex,
			lineIndex,
			flatIndex: linesBefore + lineIndex,
			threads: ending,
		});
	}

	if (options.composer && composerSitsUnder(options.composer, path, numbers)) {
		rows.push({ kind: "composer", path, hunkIndex });
	}
}

function rowsAboveFile(
	file: FileDiff,
	threads: Thread[],
	composer: ComposerPlace | null,
): DiffRow[] {
	const { path } = file;
	const rows: DiffRow[] = [];
	if (threads.length > 0) {
		const key = commentKey("file", path);
		rows.push({ kind: "comment", key, path, ...FIRST_LINE, threads });
	}
	if (composer && composerOpensAbove(composer, file)) {
		rows.push({ kind: "composer", path, hunkIndex: 0 });
	}

	return rows;
}

/** The threads on lines the diff leaves out just before the hunk at
 *  `hunkIndex`, or after the last hunk when that is one past it. */
function gapRows(
	path: string,
	hunkIndex: number,
	gaps: FileThreads["gaps"],
): DiffRow[] {
	const threads = gaps.get(hunkIndex);
	if (!threads) return [];

	const key = commentKey("gap", path, hunkIndex);
	return [{ kind: "comment", key, path, ...FIRST_LINE, threads }];
}

/** A comment row that hangs under no line takes the first line's indices. */
const FIRST_LINE = { hunkIndex: 0, lineIndex: 0, flatIndex: 0 } as const;

function commentKey(...place: (string | number)[]): string {
	return `comment:${JSON.stringify(place)}`;
}

function columnsOf(
	line: DiffLine,
	{ tabSize, invisibles }: BuildOptions,
): number {
	return displayColumns(line.content, tabSize, invisibles);
}

function largestLineNumber(
	files: readonly FileDiff[],
	{ collapsed }: BuildOptions,
): number {
	let largest = 0;
	for (const { path, hunks } of files) {
		if (collapsed.has(path)) continue;

		for (const { lines } of hunks) {
			for (const { old_lineno, new_lineno } of lines) {
				largest = Math.max(largest, old_lineno ?? 0, new_lineno ?? 0);
			}
		}
	}

	return largest;
}
