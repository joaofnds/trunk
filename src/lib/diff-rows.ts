/**
 * The diff views' row model: a pure projection of a diff into the flat,
 * heterogeneous row list a virtual list renders. No DOM, no runes — this is the
 * seat the exhaustive tests sit in, because a virtualized render under jsdom
 * reports a zero-height viewport and truncates silently.
 */

import type { Snippet } from "svelte";
import { binarySummary } from "./binary-file.js";
import { BAR_HEIGHT, UNIT } from "./chrome-heights.js";
import {
	commentsForLine,
	rangeOn,
	threadsBetweenHunks,
	threadsOnWholeFile,
	threadsStartingOn,
} from "./comment-matching.js";
import { type PairedRow, pairLines } from "./diff-utils.js";
import { displayColumns } from "./display-columns.js";
import { filterThreads, mostUrgentTone } from "./review-filter.js";
import { type RowMetrics, rowHeightFor } from "./row-metrics.js";
import type {
	ContentMode,
	DiffLine,
	FileDiff,
	ReviewFilter,
	ReviewTone,
	Side,
	Thread,
} from "./types.js";

/** The gutter pill on a line where threads start: how many, in which state. */
export interface LineMarker {
	count: number;
	tone: ReviewTone;
	threads: readonly Thread[];
}

export interface AttachedRange {
	readonly thread: Thread;
	readonly side: Side;
	readonly startRow: number;
	readonly commentRow: number;
	overlaps: boolean;
}

export interface RangeEdge {
	readonly threadId: string;
	readonly side: Side;
	readonly start: boolean;
	readonly gap?: true;
}

export type DiffRow =
	| {
			kind: "file-header";
			path: string;
			oldPath: string | null;
			collapsed: boolean;
	  }
	| { kind: "binary"; path: string; text: string }
	| { kind: "hunk-header"; path: string; hunkIdx: number; header: string }
	| {
			kind: "line";
			path: string;
			hunkIdx: number;
			lineIdx: number;
			flatIdx: number;
			line: DiffLine;
			/** Display columns the content occupies, from the same pass. */
			columns: number;
			marker: LineMarker | null;
	  }
	| {
			kind: "pair";
			path: string;
			hunkIdx: number;
			row: PairedRow;
			/** Display columns each side's content occupies, from the same pass. */
			leftColumns: number;
			rightColumns: number;
			markerLeft: LineMarker | null;
			markerRight: LineMarker | null;
	  }
	| {
			kind: "comment";
			key: string;
			path: string;
			hunkIdx: number;
			lineIdx: number;
			flatIdx: number;
			threads: Thread[];
			attachedRanges?: ReadonlyMap<string, AttachedRange>;
	  }
	| { kind: "composer"; path: string; hunkIdx: number };

/** Where an open comment composer sits: under the last line its range covers,
 * or above the file's first line when the comment is on the whole file. */
export interface ComposerPlace {
	path: string;
	side: Side;
	endLine: number;
	wholeFile?: boolean;
}

export type ComposerPlacement = "row" | "block" | "footer";

/** An open draft and the source range it follows through the diff views. */
export interface DiffComposer {
	place: ComposerPlace & { startLine: number };
	card: Snippet<[ComposerPlacement]>;
}

/** One hunk's place in the rendered document. The sequence is an ordinal one,
 *  not a per-file index: `[` and `]` step through every hunk of every rendered
 *  file in order, so a hunk-indexed array would collide across files. */
export interface HunkNavEntry {
	path: string;
	hunkIdx: number;
	/** The hunk's header row in hunk mode, its first line row in full mode. */
	rowIndex: number;
}

export interface DiffRowModel {
	rows: DiffRow[];
	/** The rows between a visible range’s first line and its comment. */
	rangeEdges?: ReadonlyMap<number, RangeEdge>;
	rangeAttachments?: ReadonlyMap<string, AttachedRange>;
	/** Every rendered hunk, in document order. */
	hunkNav: HunkNavEntry[];
	/** Digits of the largest line number, plus one. */
	gutterChars: number;
	/** Width of the thread-marker column, reserved on every line whether or not
	 *  a thread shows, so showing or hiding threads never moves the code. */
	markerChars: number;
	/** Widest content per column, in display columns. */
	columns: number[];
}

export interface BuildOptions {
	content: ContentMode;
	comments: Thread[];
	reviewFilter: ReviewFilter;
	collapsed: Set<string>;
	/** Whether the view shows a per-file header bar, as the multi-file views do. */
	fileHeaders: boolean;
	tabSize: number;
	invisibles: boolean;
	/** The open composer's place, or nothing when none is open in this view. */
	composer?: ComposerPlace | null;
}

/** Heights the fixed row shapes declare rather than discover. Each row's own
 *  CSS sets its height from the matching custom property below, so the height
 *  function and the rendered row cannot disagree: a toolbar change that alters
 *  a row's height has to change this number. */
export const FIXED_ROW_HEIGHTS = {
	fileHeader: BAR_HEIGHT,
	hunkHeader: BAR_HEIGHT,
	binary: 8 * UNIT,
	/** The composer card and the row's padding around it. The card fills the
	 *  row, so its text area takes whatever the header and actions leave. */
	composer: 41 * UNIT,
} as const;

/** The custom properties the rows read, declared from the same numbers. */
export const FIXED_ROW_HEIGHT_VARS = {
	"--diff-file-header-height": `${FIXED_ROW_HEIGHTS.fileHeader}px`,
	"--diff-hunk-header-height": `${FIXED_ROW_HEIGHTS.hunkHeader}px`,
	"--diff-binary-row-height": `${FIXED_ROW_HEIGHTS.binary}px`,
	"--diff-composer-row-height": `${FIXED_ROW_HEIGHTS.composer}px`,
} as const;

/** Total diff lines across files — the `lines` attribute every view's
 *  `diff.buildRows` observation reports. */
export function countLines(diffs: FileDiff[]): number {
	let total = 0;
	for (const fd of diffs) {
		for (const hunk of fd.hunks) total += hunk.lines.length;
	}
	return total;
}

export function buildInlineRows(
	fileDiffs: FileDiff[],
	opts: BuildOptions,
): DiffRowModel {
	const rows: DiffRow[] = [];
	const hunkNav: HunkNavEntry[] = [];
	let widest = 0;
	let maxLineNumber = 0;

	for (const fd of fileDiffs) {
		const collapsed = opts.collapsed.has(fd.path);

		if (opts.fileHeaders) {
			rows.push({
				kind: "file-header",
				path: fd.path,
				oldPath: fd.old_path,
				collapsed,
			});
		}
		if (collapsed) continue;

		if (fd.is_binary) {
			rows.push({ kind: "binary", path: fd.path, text: binarySummary(fd) });
			continue;
		}
		let flatIdx = 0;
		const visibleComments = filterThreads(opts.comments, opts.reviewFilter);
		const gaps = threadsBetweenHunks(visibleComments, fd.hunks);
		rows.push(...rowsAboveFile(fd, opts, visibleComments));

		for (const [hunkIdx, hunk] of fd.hunks.entries()) {
			rows.push(...gapRows(fd.path, hunkIdx, gaps[hunkIdx]));
			hunkNav.push({ path: fd.path, hunkIdx, rowIndex: rows.length });

			if (opts.content === "hunk") {
				rows.push({
					kind: "hunk-header",
					path: fd.path,
					hunkIdx,
					header: hunk.header,
				});
			}

			for (const [lineIdx, line] of hunk.lines.entries()) {
				const columns = displayColumns(
					line.content,
					opts.tabSize,
					opts.invisibles,
				);

				widest = Math.max(widest, columns);
				maxLineNumber = Math.max(
					maxLineNumber,
					line.old_lineno ?? 0,
					line.new_lineno ?? 0,
				);

				const visibleThreads = threadsAcross(
					commentsForLine,
					visibleComments,
					line,
				);

				rows.push({
					kind: "line",
					path: fd.path,
					hunkIdx,
					lineIdx,
					flatIdx,
					line,
					columns,
					marker: markerFor(
						threadsAcross(threadsStartingOn, visibleComments, line),
					),
				});

				if (visibleThreads.length > 0) {
					rows.push({
						kind: "comment",
						key: commentKey("line", fd.path, hunkIdx, lineIdx),
						path: fd.path,
						hunkIdx,
						lineIdx,
						flatIdx,
						threads: visibleThreads,
					});
				}

				if (
					composerEndsOn(opts.composer, fd.path, "Old", line.old_lineno) ||
					composerEndsOn(opts.composer, fd.path, "New", line.new_lineno)
				) {
					rows.push({ kind: "composer", path: fd.path, hunkIdx });
				}

				flatIdx++;
			}
		}

		rows.push(...gapRows(fd.path, fd.hunks.length, gaps[fd.hunks.length]));
	}

	return {
		rows,
		hunkNav,
		gutterChars: String(maxLineNumber).length + 1,
		markerChars: MARKER_CHARS,
		columns: [widest],
	};
}

/** The split view's model: one row per paired line rather than one per line.
 *  It pairs within each hunk, as `buildInlineRows` iterates them, so a pair row
 *  reports the hunk index its gutter callbacks need. */
export function buildSplitRows(
	fileDiffs: FileDiff[],
	opts: BuildOptions,
): DiffRowModel {
	const rows: DiffRow[] = [];
	const hunkNav: HunkNavEntry[] = [];
	let widestLeft = 0;
	let widestRight = 0;
	let maxLineNumber = 0;

	const columnsOf = (line: DiffLine): number =>
		displayColumns(line.content, opts.tabSize, opts.invisibles);

	for (const fd of fileDiffs) {
		const collapsed = opts.collapsed.has(fd.path);

		if (opts.fileHeaders) {
			rows.push({
				kind: "file-header",
				path: fd.path,
				oldPath: fd.old_path,
				collapsed,
			});
		}
		if (collapsed) continue;

		if (fd.is_binary) {
			rows.push({ kind: "binary", path: fd.path, text: binarySummary(fd) });
			continue;
		}
		let flatBase = 0;
		const visibleComments = filterThreads(opts.comments, opts.reviewFilter);
		const gaps = threadsBetweenHunks(visibleComments, fd.hunks);
		rows.push(...rowsAboveFile(fd, opts, visibleComments));

		for (const [hunkIdx, hunk] of fd.hunks.entries()) {
			rows.push(...gapRows(fd.path, hunkIdx, gaps[hunkIdx]));
			hunkNav.push({ path: fd.path, hunkIdx, rowIndex: rows.length });

			if (opts.content === "hunk") {
				rows.push({
					kind: "hunk-header",
					path: fd.path,
					hunkIdx,
					header: hunk.header,
				});
			}

			for (const line of hunk.lines) {
				maxLineNumber = Math.max(
					maxLineNumber,
					line.old_lineno ?? 0,
					line.new_lineno ?? 0,
				);
			}

			for (const pair of pairLines(hunk.lines)) {
				const leftColumns = pair.left ? columnsOf(pair.left.line) : 0;
				const rightColumns = pair.right ? columnsOf(pair.right.line) : 0;

				widestLeft = Math.max(widestLeft, leftColumns);
				widestRight = Math.max(widestRight, rightColumns);

				const rightThreads = commentsForLine(
					visibleComments,
					"New",
					pair.right?.line.new_lineno,
				);
				const leftThreads = commentsForLine(
					visibleComments,
					"Old",
					pair.left?.line.old_lineno,
				);
				const visibleThreads = [...rightThreads, ...leftThreads];

				rows.push({
					kind: "pair",
					path: fd.path,
					hunkIdx,
					row: pair,
					leftColumns,
					rightColumns,
					markerLeft: markerFor(
						threadsStartingOn(
							visibleComments,
							"Old",
							pair.left?.line.old_lineno,
						),
					),
					markerRight: markerFor(
						threadsStartingOn(
							visibleComments,
							"New",
							pair.right?.line.new_lineno,
						),
					),
				});

				if (visibleThreads.length > 0) {
					// The right side anchors the row where it exists: it is the side
					// the gutter arms selection from, and the one a New-side comment
					// resolves against. A phantom right leaves the left side.
					const anchor = pair.right ?? pair.left;
					if (anchor) {
						rows.push({
							kind: "comment",
							key: commentKey("line", fd.path, hunkIdx, anchor.lineIdx),
							path: fd.path,
							hunkIdx,
							lineIdx: anchor.lineIdx,
							flatIdx: flatBase + anchor.lineIdx,
							threads: visibleThreads,
						});
					}
				}

				if (
					composerEndsOn(
						opts.composer,
						fd.path,
						"Old",
						pair.left?.line.old_lineno,
					) ||
					composerEndsOn(
						opts.composer,
						fd.path,
						"New",
						pair.right?.line.new_lineno,
					)
				) {
					rows.push({ kind: "composer", path: fd.path, hunkIdx });
				}
			}

			flatBase += hunk.lines.length;
		}

		rows.push(...gapRows(fd.path, fd.hunks.length, gaps[fd.hunks.length]));
	}

	return {
		rows,
		hunkNav,
		gutterChars: String(maxLineNumber).length + 1,
		markerChars: MARKER_CHARS,
		columns: [widestLeft, widestRight],
	};
}

export function attachRanges(model: DiffRowModel): DiffRowModel {
	const rangeAttachments = new Map<string, AttachedRange>();
	const rows = model.rows.map((row, index) => {
		if (row.kind !== "comment" || row.lineIdx < 0) return row;

		const attachedRanges = new Map<string, AttachedRange>();
		for (const thread of row.threads) {
			const range = drawnRange(model.rows, index, thread);
			if (!range) continue;

			attachedRanges.set(thread.id, range);
			rangeAttachments.set(thread.id, range);
		}
		return attachedRanges.size > 0 ? { ...row, attachedRanges } : row;
	});
	if (rangeAttachments.size === 0) return model;

	const ranges = [...rangeAttachments.values()].sort(
		(left, right) => left.startRow - right.startRow,
	);
	// The range with the furthest end tells us whether the next range shares
	// any visible code rows, including ranges on opposite sides in split view.
	let furthest: AttachedRange | undefined;
	for (const range of ranges) {
		if (furthest && range.startRow < furthest.commentRow) {
			range.overlaps = true;
			furthest.overlaps = true;
		}
		if (!furthest || range.commentRow > furthest.commentRow) furthest = range;
	}

	const rangeEdges = new Map<number, RangeEdge>();
	for (const { startRow } of ranges) {
		const row = rows[startRow];
		if (row.kind === "line") {
			rows[startRow] = { ...row, marker: unrepresentedMarker(row.marker) };
		} else if (row.kind === "pair") {
			rows[startRow] = {
				...row,
				markerLeft: unrepresentedMarker(row.markerLeft),
				markerRight: unrepresentedMarker(row.markerRight),
			};
		}
	}
	for (const range of ranges) {
		if (range.overlaps) continue;
		for (let index = range.startRow; index < range.commentRow; index++) {
			const edge = edgeFor(range, rows[index], index);
			if (edge) rangeEdges.set(index, edge);
		}
	}
	return { ...model, rows, rangeAttachments, rangeEdges };

	function unrepresentedMarker(marker: LineMarker | null): LineMarker | null {
		return (
			marker &&
			markerFor(
				marker.threads.filter((thread) => !rangeAttachments.has(thread.id)),
			)
		);
	}
}

export function rangeEdgeAt(
	model: DiffRowModel,
	index: number,
	activeThreadId: string | null,
): RangeEdge | undefined {
	const range = activeThreadId
		? model.rangeAttachments?.get(activeThreadId)
		: undefined;
	const active = range && edgeFor(range, model.rows[index], index);
	return active ?? model.rangeEdges?.get(index);
}

function edgeFor(
	range: AttachedRange,
	row: DiffRow,
	index: number,
): RangeEdge | undefined {
	if (index < range.startRow || index >= range.commentRow) return;

	const numbers = lineNumbersOf(row);
	if (!numbers) return;

	const line = range.side === "Old" ? numbers.oldLine : numbers.newLine;
	return {
		threadId: range.thread.id,
		side: range.side,
		start: index === range.startRow,
		...(line == null ? { gap: true } : {}),
	};
}

function drawnRange(
	rows: DiffRow[],
	body: number,
	thread: Thread,
): AttachedRange | undefined {
	const old = rangeOn(thread, "Old");
	const range = old ?? rangeOn(thread, "New");
	if (thread.stale || !range || range.start >= range.end) return;

	const side = old ? "Old" : "New";
	let expected = range.end;
	for (let index = body - 1; index >= 0; index--) {
		const row = rows[index];
		if (row.path !== rows[body].path) break;

		const numbers = lineNumbersOf(row);
		const line = old ? numbers?.oldLine : numbers?.newLine;
		if (line == null) continue;

		if (line !== expected) break;

		if (line === range.start) {
			return {
				thread,
				side,
				startRow: index,
				commentRow: body,
				overlaps: false,
			};
		}
		expected--;
	}
}

function isChangeRow(row: DiffRow | undefined): boolean {
	if (row?.kind === "line") return isChange(row.line);
	if (row?.kind !== "pair") return false;

	const { left, right } = row.row;
	return (
		(left !== null && isChange(left.line)) ||
		(right !== null && isChange(right.line))
	);
}

function isChange(line: DiffLine): boolean {
	return line.origin === "Add" || line.origin === "Delete";
}

function isThreadRow(row: DiffRow | undefined): boolean {
	return row?.kind === "comment";
}

/**
 * The rows `]` and `[` step between, in order: each hunk's first row when the
 * rows show hunks, and the first row of each run of changed lines when they
 * show the file whole. A file shown whole arrives as one hunk, so stepping
 * between hunks there would have nowhere to go. Computed when a step asks for
 * it rather than while the rows are built, so a stage or an unstage, which
 * rebuilds them, pays nothing for it.
 */
export function stepRows(model: DiffRowModel, content: ContentMode): number[] {
	if (content === "hunk") return model.hunkNav.map((entry) => entry.rowIndex);

	const starts: number[] = [];
	let priorChange = false;
	for (const [index, row] of model.rows.entries()) {
		if (isThreadRow(row)) continue;

		const changed = isChangeRow(row);
		if (changed && !priorChange) starts.push(index);

		priorChange = changed;
	}
	return starts;
}

/** Where the run of changed lines starting at `start` ends, exclusive. */
export function changeRunEnd(model: DiffRowModel, start: number): number {
	let end = start;
	while (isChangeRow(model.rows[end]) || isThreadRow(model.rows[end])) end++;
	return end;
}

/** The row rendering one line of one hunk, or -1 when the model carries no such
 *  row — a collapsed file has none. The scan starts at the hunk and stops at the
 *  line, so it costs the hunk's length rather than the file's: a per-line lookup
 *  table would be rebuilt on every stage and unstage, which is the surface's
 *  primary gesture, to save one lookup per keypress. */
export function rowIndexForLine(
	model: DiffRowModel,
	path: string,
	hunkIdx: number,
	lineIdx: number,
): number {
	const nav = model.hunkNav.find(
		(entry) => entry.path === path && entry.hunkIdx === hunkIdx,
	);
	if (!nav) return -1;

	for (let index = nav.rowIndex; index < model.rows.length; index++) {
		const row = model.rows[index];
		if (row.kind === "file-header" || row.kind === "binary") break;
		if (row.path !== path || row.hunkIdx !== hunkIdx) break;
		if (row.kind === "line" && row.lineIdx === lineIdx) return index;
		// A Context line sits on both sides under the same index, so either match
		// names the same row.
		if (
			row.kind === "pair" &&
			(row.row.left?.lineIdx === lineIdx || row.row.right?.lineIdx === lineIdx)
		) {
			return index;
		}
	}

	return -1;
}

/** Where a reader is in a diff, in terms every layout and content mode shares:
 *  the file, and the old and new numbers of the line at the top. Row, hunk and
 *  line indices do not carry over, since hunks and full file number them apart. */
export interface ReadingLine {
	readonly path: string;
	readonly oldLine: number | null;
	readonly newLine: number | null;
}

function lineNumbersOf(row: DiffRow): ReadingLine | null {
	if (row.kind === "line") {
		return {
			path: row.path,
			oldLine: row.line.old_lineno,
			newLine: row.line.new_lineno,
		};
	}
	if (row.kind === "pair") {
		return {
			path: row.path,
			oldLine: row.row.left?.line.old_lineno ?? null,
			newLine: row.row.right?.line.new_lineno ?? null,
		};
	}

	return null;
}

/** The first line at or after `index`, or null when no line follows it. */
export function readingLineAt(
	model: DiffRowModel,
	index: number,
): ReadingLine | null {
	for (let at = Math.max(0, index); at < model.rows.length; at++) {
		const numbers = lineNumbersOf(model.rows[at]);
		if (numbers) return numbers;
	}

	return null;
}

/** The matching line or the next displayed line on the same file and side.
 *  When the reading line is past the displayed tail, use the last line on
 *  that side. A removed line is matched on the old side. */
export function rowIndexForReadingLine(
	model: DiffRowModel,
	reading: ReadingLine,
): number {
	const side = reading.newLine === null ? "oldLine" : "newLine";
	const line = reading[side];
	if (line === null) return -1;

	let last = -1;
	for (let index = 0; index < model.rows.length; index++) {
		const numbers = lineNumbersOf(model.rows[index]);
		if (!numbers || numbers.path !== reading.path) continue;
		const number = numbers[side];
		if (number === null) continue;

		if (number >= line) return index;
		last = index;
	}

	return last;
}

/** The comment row drawing a thread that starts on `startLine` of `side`, or -1
 *  when no row draws one. A thread on a line no hunk shows has no line to scroll
 *  to, so its comment row is the only place it is on screen. */
export function rowIndexForThread(
	model: DiffRowModel,
	path: string,
	side: Side,
	startLine: number,
): number {
	return model.rows.findIndex(
		(row) =>
			row.kind === "comment" &&
			row.path === path &&
			row.threads.some((thread) => rangeOn(thread, side)?.start === startLine),
	);
}

function commentKey(
	kind: "file" | "gap" | "line",
	path: string,
	hunk?: number,
	line?: number,
): string {
	return `comment:${JSON.stringify([kind, path, hunk, line])}`;
}

/** A comment row that hangs under no line takes the first line's indices. */
const FIRST_LINE = { hunkIdx: 0, lineIdx: 0, flatIdx: 0 } as const;

/** The comment row for the threads in one gap between hunks. */
function gapRows(path: string, hunkIdx: number, threads: Thread[]): DiffRow[] {
	if (threads.length === 0) return [];

	return [
		{
			kind: "comment",
			key: commentKey("gap", path, hunkIdx),
			path,
			...FIRST_LINE,
			threads,
		},
	];
}

/** Two cells wide plus one for the gap: room for a count of up to 99. */
const MARKER_CHARS = 3;

function markerFor(threads: readonly Thread[]): LineMarker | null {
	const tone = mostUrgentTone(threads);
	return tone === null ? null : { count: threads.length, tone, threads };
}

/** One matcher's threads on either side of an inline line. */
function threadsAcross(
	match: typeof threadsStartingOn,
	comments: Thread[],
	line: DiffLine,
): Thread[] {
	return [
		...match(comments, "New", line.new_lineno),
		...match(comments, "Old", line.old_lineno),
	];
}

/** Code and chrome have computed heights. Each comment group has a key tied
 *  to its anchor so changes to the cards leave the measured row mounted. */
export function rowHeights(
	model: DiffRowModel,
	metrics: RowMetrics,
	availableColumns: number,
	wrap: boolean,
): (number | string)[] {
	return model.rows.map((row) =>
		heightOf(row, metrics, availableColumns, wrap),
	);
}

function heightOf(
	row: DiffRow,
	metrics: RowMetrics,
	availableColumns: number,
	wrap: boolean,
): number | string {
	if (row.kind === "line") {
		if (!wrap) return metrics.lineHeightPx;
		return rowHeightFor(row.columns, availableColumns, metrics);
	}

	if (row.kind === "pair") {
		if (!wrap) return metrics.lineHeightPx;

		// The taller side sets the row: a max of two heights that never
		// under-predict cannot under-predict either.
		return Math.max(
			rowHeightFor(row.leftColumns, availableColumns, metrics),
			rowHeightFor(row.rightColumns, availableColumns, metrics),
		);
	}

	if (row.kind === "comment") return row.key;

	if (row.kind === "composer") return FIXED_ROW_HEIGHTS.composer;
	if (row.kind === "file-header") return FIXED_ROW_HEIGHTS.fileHeader;
	if (row.kind === "hunk-header") return FIXED_ROW_HEIGHTS.hunkHeader;

	return FIXED_ROW_HEIGHTS.binary;
}

/** Whether a line the views draw is the one the composer sits under. */
export function diffHoldsComposer(
	fileDiffs: FileDiff[],
	place: ComposerPlace,
	collapsed: Set<string>,
): boolean {
	return fileDiffs.some(
		(fd) =>
			fd.path === place.path &&
			!collapsed.has(fd.path) &&
			(composerOpensAbove(place, fd) ||
				fd.hunks.some((hunk) =>
					hunk.lines.some(
						(line) =>
							composerEndsOn(place, fd.path, "Old", line.old_lineno) ||
							composerEndsOn(place, fd.path, "New", line.new_lineno),
					),
				)),
	);
}

/** What opens a file before its first line: the threads about the whole file,
 *  then a composer for a new one, as a line's threads come before its composer. */
function rowsAboveFile(
	fd: FileDiff,
	opts: BuildOptions,
	visibleComments: Thread[],
): DiffRow[] {
	const rows: DiffRow[] = [];
	const threads = threadsOnWholeFile(visibleComments, fd.path);
	if (threads.length > 0) {
		rows.push({
			kind: "comment",
			key: commentKey("file", fd.path),
			path: fd.path,
			...FIRST_LINE,
			threads,
		});
	}
	if (composerOpensAbove(opts.composer, fd)) {
		rows.push({ kind: "composer", path: fd.path, hunkIdx: 0 });
	}

	return rows;
}

function composerOpensAbove(
	composer: ComposerPlace | null | undefined,
	fd: FileDiff,
): boolean {
	return (
		composer?.wholeFile === true &&
		composer.path === fd.path &&
		!fd.is_binary &&
		fd.hunks.length > 0
	);
}

function composerEndsOn(
	composer: ComposerPlace | null | undefined,
	path: string,
	side: Side,
	lineno: number | null | undefined,
): boolean {
	return (
		composer != null &&
		composer.wholeFile !== true &&
		composer.path === path &&
		composer.side === side &&
		composer.endLine === lineno
	);
}
