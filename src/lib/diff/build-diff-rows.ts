import type {
	DiffHunk,
	DiffLine,
	FileDiff,
	Thread,
} from "../command-replies.js";
import { displayColumns } from "../display-columns.js";
import { pairLines } from "../files/line-pairs.js";
import type { LineNumbers } from "../files/shown-file.js";
import {
	type FileThreads,
	indexFileThreads,
	threadsByFile,
} from "../review/comment-matching.js";
import {
	type ComposerPlace,
	composerOpensAbove,
	composerSitsUnder,
} from "../review/composer-place.js";
import type { ContentMode, ReviewFilter } from "../types.js";
import { binarySummary } from "./binary-file.js";
import type { DiffRow, DiffRowModel, HunkNavEntry } from "./diff-rows.js";
import { MARKER_CHARS, markerFor } from "./line-marker.js";

export interface BuildOptions {
	readonly content: ContentMode;
	readonly comments: readonly Thread[];
	readonly reviewFilter: ReviewFilter;
	readonly collapsed: ReadonlySet<string>;
	readonly fileHeaders: boolean;
	readonly tabSize: number;
	readonly invisibles: boolean;
	readonly composer: ComposerPlace | null;
}

export function buildInlineRows(
	files: readonly FileDiff[],
	options: BuildOptions,
): DiffRowModel {
	return buildRows(files, options, { columnCount: 1, rowsOf: linesOf });
}

export function buildSplitRows(
	files: readonly FileDiff[],
	options: BuildOptions,
): DiffRowModel {
	return buildRows(files, options, { columnCount: 2, rowsOf: pairsOf });
}

export function countLines(files: readonly FileDiff[]): number {
	return files.reduce(
		(total, { hunks }) =>
			hunks.reduce((sum, { lines }) => sum + lines.length, total),
		0,
	);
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
	readonly #hunkNav: HunkNavEntry[] = [];
	readonly #widest: number[];

	constructor(
		private readonly options: BuildOptions,
		private readonly layout: CodeLayout,
	) {
		this.#widest = new Array<number>(layout.columnCount).fill(0);
	}

	addFile(file: FileDiff, comments: readonly Thread[]): void {
		const { path, hunks } = file;
		const collapsed = this.options.collapsed.has(path);
		if (this.options.fileHeaders) {
			const oldPath = file.old_path;
			this.#rows.push({ kind: "file-header", path, oldPath, collapsed });
		}
		if (collapsed) return;

		if (file.is_binary) {
			this.#rows.push({ kind: "binary", path, text: binarySummary(file) });
			return;
		}

		const threads = indexFileThreads(comments, hunks);
		this.#rows.push(
			...rowsAboveFile(file, threads.wholeFile, this.options.composer),
		);
		this.#addHunks(file, threads);
		this.#rows.push(...gapRows(path, hunks.length, threads.gaps));
	}

	model(gutterChars: number): DiffRowModel {
		return {
			rows: this.#rows,
			hunkNav: this.#hunkNav,
			gutterChars,
			markerChars: MARKER_CHARS,
			columns: this.#widest,
			rangeEdges: new Map(),
			rangeAttachments: new Map(),
		};
	}

	#addHunks({ path, hunks }: FileDiff, threads: FileThreads): void {
		let linesBefore = 0;
		for (const [hunkIndex, hunk] of hunks.entries()) {
			this.#rows.push(...gapRows(path, hunkIndex, threads.gaps));
			this.#hunkNav.push({ path, hunkIndex, rowIndex: this.#rows.length });
			if (this.options.content === "hunk") {
				this.#rows.push({
					kind: "hunk-header",
					path,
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
		this.#widest[side] = Math.max(this.#widest[side], columns);
	}
}

function buildRows(
	files: readonly FileDiff[],
	options: BuildOptions,
	layout: CodeLayout,
): DiffRowModel {
	const comments = threadsByFile(options.comments, options.reviewFilter);
	const built = new RowsBeingBuilt(options, layout);
	for (const file of files) {
		built.addFile(file, comments.get(file.path) ?? []);
	}

	return built.model(String(largestLineNumber(files, options)).length + 1);
}

function* linesOf(hunk: DiffHunk, at: HunkSpot): Generator<DiffRow> {
	const { path, hunkIndex, linesBefore, threads } = at;

	for (const [lineIndex, line] of hunk.lines.entries()) {
		const numbers = { oldLine: line.old_lineno, newLine: line.new_lineno };
		yield {
			kind: "line",
			path,
			hunkIndex,
			lineIndex,
			flatIndex: linesBefore + lineIndex,
			line,
			columns: columnsOf(line, at.options),
			marker: markerFor(threads.starts.across(numbers)),
		};
		yield* rowsUnder(lineIndex, numbers, at);
	}
}

function* pairsOf(hunk: DiffHunk, at: HunkSpot): Generator<DiffRow> {
	const { path, hunkIndex, threads } = at;

	for (const row of pairLines(hunk.lines)) {
		const { left, right } = row;
		// The new side is the one the gutter arms a selection from, so it anchors
		// what hangs under the pair wherever it has a line.
		const anchor = right ?? left;
		if (!anchor) continue;

		const oldLine = left?.line.old_lineno ?? null;
		const newLine = right?.line.new_lineno ?? null;
		yield {
			kind: "pair",
			path,
			hunkIndex,
			row,
			leftColumns: left ? columnsOf(left.line, at.options) : 0,
			rightColumns: right ? columnsOf(right.line, at.options) : 0,
			markerLeft: markerFor(threads.starts.on("Old", oldLine)),
			markerRight: markerFor(threads.starts.on("New", newLine)),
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
			path,
			hunkIndex,
			lineIndex,
			flatIndex: linesBefore + lineIndex,
			threads: ending,
		};
	}

	if (options.composer && composerSitsUnder(options.composer, path, numbers)) {
		yield { kind: "composer", path, hunkIndex };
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
		rows.push({
			kind: "comment",
			key,
			path: file.path,
			...FIRST_LINE,
			threads,
		});
	}
	if (composer && composerOpensAbove(composer, file)) {
		rows.push({ kind: "composer", path: file.path, hunkIndex: 0 });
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
	return [{ kind: "comment", key, path, ...FIRST_LINE, threads }];
}

const FIRST_LINE = { hunkIndex: 0, lineIndex: 0, flatIndex: 0 } as const;

function commentKey(...place: readonly (string | number)[]): string {
	return `comment:${JSON.stringify(place)}`;
}

function columnsOf(line: DiffLine, options: BuildOptions): number {
	return displayColumns(line.content, options);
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
