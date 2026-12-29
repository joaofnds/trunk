import type {
	DiffHunk,
	DiffLine,
	FileDiff,
	Thread,
} from "../command-replies.js";
import { displayColumns } from "../display-columns.js";
import type { ContentMode } from "../files/diff-modes.js";
import { pairLines } from "../files/line-pairs.js";
import type { LineNumbers } from "../files/shown-file.js";
import { itemAt } from "../item-at.js";
import {
	type FileThreads,
	indexFileThreads,
} from "../review/comment-matching.js";
import {
	type ComposerPlace,
	composerOpensAbove,
	composerSitsUnder,
} from "../review/composer-place.js";
import { filterThreads, type ReviewFilter } from "../review/review-filter.js";
import { threadsOnFile } from "../review/thread-location.js";
import { codeLine } from "./diff-line.js";
import type { DiffRow, DiffRowModel } from "./diff-rows.js";
import { endingNotes } from "./ending-notes.js";
import { MARKER_CHARS, markerFor } from "./line-marker.js";

/** The columns an ending note takes beside its letters: one before it, and one for
 *  its frame. */
const ENDING_NOTE_FRAME = 2;

export interface BuildOptions {
	readonly content: ContentMode;
	readonly comments: readonly Thread[];
	readonly reviewFilter: ReviewFilter;
	readonly tabSize: number;
	readonly invisibles: boolean;
	readonly composer: ComposerPlace | null;
}

export function buildInlineRows(
	file: FileDiff,
	options: BuildOptions,
): DiffRowModel {
	return buildRows(file, options, { columnCount: 1, rowsOf: linesOf });
}

export function buildSplitRows(
	file: FileDiff,
	options: BuildOptions,
): DiffRowModel {
	return buildRows(file, options, { columnCount: 2, rowsOf: pairsOf });
}

export function countLines(file: FileDiff): number {
	return file.hunks.reduce((sum, { lines }) => sum + lines.length, 0);
}

interface CodeLayout {
	readonly columnCount: number;
	readonly rowsOf: (hunk: DiffHunk, at: HunkSpot) => Iterable<DiffRow>;
}

interface HunkSpot {
	readonly path: string;
	readonly hunkIndex: number;
	readonly linesBefore: number;
	readonly threads: FileThreads;
	readonly options: BuildOptions;
}

class RowsBeingBuilt {
	readonly #rows: DiffRow[] = [];
	readonly #hunkStarts: number[] = [];
	readonly #widest: number[];

	constructor(
		private readonly file: FileDiff,
		private readonly options: BuildOptions,
		private readonly layout: CodeLayout,
	) {
		this.#widest = new Array<number>(layout.columnCount).fill(0);
	}

	addFile(comments: readonly Thread[]): void {
		const file = this.file;
		const { path, hunks } = file;
		const threads = indexFileThreads(comments, hunks);

		this.#rows.push(
			...rowsAboveFile(file, threads.wholeFile, this.options.composer),
		);
		this.#addHunks(threads);
		this.#rows.push(...gapRows(path, hunks.length, threads.gaps));
	}

	model(gutterChars: number): DiffRowModel {
		return {
			path: this.file.path,
			rows: this.#rows,
			hunkStarts: this.#hunkStarts,
			gutterChars,
			markerChars: MARKER_CHARS,
			columns: this.#widest,
			rangeEdges: new Map(),
			rangeAttachments: new Map(),
		};
	}

	#addHunks(threads: FileThreads): void {
		const { path, hunks } = this.file;
		let linesBefore = 0;
		for (const [hunkIndex, hunk] of hunks.entries()) {
			this.#rows.push(...gapRows(path, hunkIndex, threads.gaps));
			this.#hunkStarts.push(this.#rows.length);
			if (this.options.content === "hunk") {
				this.#rows.push({
					kind: "hunk-header",
					hunkIndex,
					header: hunk.header,
				});
			}

			const at = {
				path,
				hunkIndex,
				linesBefore,
				threads,
				options: this.options,
			};
			for (const row of this.layout.rowsOf(hunk, at)) this.#addCode(row);
			linesBefore += hunk.lines.length;
		}
	}

	#addCode(row: DiffRow): void {
		this.#rows.push(row);
		if (row.kind === "line") this.#widen(0, row.columns);
		if (row.kind === "pair") {
			this.#widen(0, row.leftColumns);
			this.#widen(1, row.rightColumns);
		}
	}

	#widen(side: 0 | 1, columns: number): void {
		this.#widest[side] = Math.max(itemAt(this.#widest, side), columns);
	}
}

function buildRows(
	file: FileDiff,
	options: BuildOptions,
	layout: CodeLayout,
): DiffRowModel {
	const built = new RowsBeingBuilt(file, options, layout);
	built.addFile(
		filterThreads(
			threadsOnFile(options.comments, file.path),
			options.reviewFilter,
		),
	);

	return built.model(String(largestLineNumber(file)).length + 1);
}

function* linesOf(hunk: DiffHunk, at: HunkSpot): Generator<DiffRow> {
	const { hunkIndex, linesBefore, threads } = at;
	const notes = endingNotes(hunk.lines, at.options);

	for (const [lineIndex, line] of hunk.lines.entries()) {
		if (line.origin === "NoNewline") continue;

		const endingNote = notes.get(lineIndex) ?? null;
		const numbers = { oldLine: line.old_lineno, newLine: line.new_lineno };
		yield {
			kind: "line",
			hunkIndex,
			lineIndex,
			flatIndex: linesBefore + lineIndex,
			line,
			columns: columnsOf(line, endingNote, at.options),
			marker: markerFor(threads.starts.across(numbers)),
			endingNote,
		};
		yield* rowsUnder(lineIndex, numbers, at);
	}
}

function* pairsOf(hunk: DiffHunk, at: HunkSpot): Generator<DiffRow> {
	const { hunkIndex, threads } = at;
	const notes = endingNotes(hunk.lines, at.options);

	for (const row of pairLines(hunk.lines)) {
		const { left, right } = row;
		// The new side is the one the gutter arms a selection from, so it anchors
		// what hangs under the pair wherever it has a line.
		const anchor = right ?? left;
		if (!anchor) continue;

		const oldLine = left?.line.old_lineno ?? null;
		const newLine = right?.line.new_lineno ?? null;
		const leftEndingNote = left && (notes.get(left.lineIndex) ?? null);
		const rightEndingNote = right && (notes.get(right.lineIndex) ?? null);
		yield {
			kind: "pair",
			hunkIndex,
			row,
			leftColumns: left ? columnsOf(left.line, leftEndingNote, at.options) : 0,
			rightColumns: right
				? columnsOf(right.line, rightEndingNote, at.options)
				: 0,
			markerLeft: markerFor(threads.starts.on("Old", oldLine)),
			markerRight: markerFor(threads.starts.on("New", newLine)),
			leftEndingNote,
			rightEndingNote,
		};
		yield* rowsUnder(anchor.lineIndex, { oldLine, newLine }, at);
	}
}

function* rowsUnder(
	lineIndex: number,
	numbers: LineNumbers,
	{ path, hunkIndex, linesBefore, threads, options }: HunkSpot,
): Generator<DiffRow> {
	const ending = threads.ends.across(numbers);
	if (ending.length > 0) {
		yield {
			kind: "comment",
			key: commentKey("line", path, hunkIndex, lineIndex),
			hunkIndex,
			lineIndex,
			flatIndex: linesBefore + lineIndex,
			threads: ending,
		};
	}

	if (options.composer && composerSitsUnder(options.composer, path, numbers)) {
		yield { kind: "composer", hunkIndex };
	}
}

function rowsAboveFile(
	file: FileDiff,
	threads: readonly Thread[],
	composer: ComposerPlace | null,
): DiffRow[] {
	const rows: DiffRow[] = [];
	if (threads.length > 0) {
		const key = commentKey("file", file.path);
		rows.push({ kind: "comment", key, ...FIRST_LINE, threads });
	}
	if (composer && composerOpensAbove(composer, file)) {
		rows.push({ kind: "composer", hunkIndex: 0 });
	}

	return rows;
}

function gapRows(
	path: string,
	hunkIndex: number,
	gaps: FileThreads["gaps"],
): DiffRow[] {
	const threads = gaps.get(hunkIndex);
	if (!threads) return [];

	const key = commentKey("gap", path, hunkIndex);

	return [{ kind: "comment", key, ...FIRST_LINE, threads }];
}

const FIRST_LINE = { hunkIndex: 0, lineIndex: 0, flatIndex: 0 } as const;

function commentKey(...place: readonly (string | number)[]): string {
	return `comment:${JSON.stringify(place)}`;
}

function columnsOf(
	line: DiffLine,
	endingNote: string | null,
	options: BuildOptions,
): number {
	const code = displayColumns(codeLine(line), options);

	return endingNote === null
		? code
		: code + endingNote.length + ENDING_NOTE_FRAME;
}

function largestLineNumber(file: FileDiff): number {
	let largest = 0;
	for (const { lines } of file.hunks) {
		for (const { old_lineno, new_lineno } of lines) {
			largest = Math.max(largest, old_lineno ?? 0, new_lineno ?? 0);
		}
	}

	return largest;
}
